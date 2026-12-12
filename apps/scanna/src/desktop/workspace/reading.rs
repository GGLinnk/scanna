//! Keep the editable reading separate from the OCR layers used by document export.

use super::{Operation, Workspace, layout};
use eframe::egui;
use scanna::{DocumentError, Page, PageNumber, Recognition};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum ReadingState {
    Ready,
    Confirm,
    Pending,
    Failed,
}

pub(in crate::desktop) struct Reading {
    sources: Vec<Page>,
    settings: Recognition,
    pub text: Vec<String>,
    pub index: usize,
    pub edited: bool,
    pub visible: bool,
    pub state: ReadingState,
    pub id: egui::Id,
}

impl Reading {
    pub(in crate::desktop) fn read(
        sources: Vec<Page>,
        settings: Recognition,
    ) -> Result<Box<Self>, DocumentError> {
        if sources.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        let sources = if sources.iter().any(|page| !page.areas().0.is_empty()) {
            sources
                .iter()
                .flat_map(Page::output_views)
                .cloned()
                .collect()
        } else {
            sources
        };
        let reader = settings.engine()?;
        let text = reader
            .read_views(&sources)
            .map(|layer| layer.map(|layer| layer.text()))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Box::new(Self {
            sources,
            settings,
            text,
            index: 0,
            visible: true,
            edited: false,
            state: ReadingState::Ready,
            // A new reading must not inherit the previous text editor's undo history.
            id: egui::Id::unique(("recognized-text", std::time::Instant::now())),
        }))
    }

    pub(in crate::desktop) fn current(&self, workspace: &Workspace) -> bool {
        let mut views = workspace.output_selection();
        self.settings == workspace.scanner.options.export.recognition
            && self
                .sources
                .iter()
                .all(|source| views.next().is_some_and(|view| view.same_view(source)))
            && views.next().is_none()
    }

    pub(in crate::desktop) fn title(&self) -> String {
        let source = &self.sources[self.index];
        match source.group() {
            Some(group) => format!("{group}   {}", source.name()),
            None => source.name().to_owned(),
        }
    }

    pub(in crate::desktop) fn can_step(&self, step: isize) -> bool {
        self.index
            .checked_add_signed(step)
            .is_some_and(|next| next < self.text.len())
    }

    pub(in crate::desktop) fn step(&mut self, step: isize) {
        if self.can_step(step) {
            self.index = self.index.saturating_add_signed(step);
        }
    }
}

impl Workspace {
    /// Returns the visible output page number and its editable text in the reading window.
    ///
    /// Text corrections affect copying only.
    /// The window can still contain an earlier selection until the operator requests a fresh read.
    pub fn recognized_page(&self) -> Option<(PageNumber, &str)> {
        let reading = self
            .edits
            .reading
            .as_ref()
            .filter(|reading| reading.visible)?;
        Some((
            PageNumber::from_index(reading.index)?,
            reading.text.get(reading.index)?.as_str(),
        ))
    }

    pub(in crate::desktop) fn recognize(&mut self, ctx: &egui::Context) {
        if let Some(reading) = &mut self.edits.reading {
            reading.visible = true;
            layout::focus(ctx, layout::READING_WINDOW);
        } else {
            self.read_selection(ctx);
        }
    }

    pub(in crate::desktop) fn read_selection(&mut self, ctx: &egui::Context) {
        if self.worker.is_some() || self.document.page().is_none() {
            return;
        }
        if let Some(reading) = &mut self.edits.reading
            && reading.edited
            && reading.state != ReadingState::Confirm
        {
            reading.state = ReadingState::Confirm;
            return;
        }
        self.start(
            Operation::Recognize(
                self.output_pages(),
                self.scanner.options.export.recognition.clone(),
            ),
            ctx,
        );
        if let Some(reading) = &mut self.edits.reading {
            reading.state = if self.worker.is_some() {
                ReadingState::Pending
            } else {
                ReadingState::Failed
            };
        }
    }

    pub(super) fn reading_failed(&mut self) {
        if let Some(reading) = &mut self.edits.reading
            && reading.state == ReadingState::Pending
        {
            reading.state = ReadingState::Failed;
        }
    }
}
