//! Keep text drafts independent of document changes until the operator applies them.

mod apply;
mod problem;

use std::collections::BTreeSet;

use super::{Operation, Workspace, layout};
use eframe::egui;
use scanna::{DocumentError, Page, PageNumber, Recognition, TextReview};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum ReadingState {
    Ready,
    Confirm,
    Pending,
    Restoring,
    Failed,
}

pub(in crate::desktop) struct Reading {
    reviews: Vec<TextReview>,
    settings: Recognition,
    problem: Option<problem::Problem>,
    pub text: Vec<String>,
    pub index: usize,
    drafts: BTreeSet<usize>,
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
        let reader = settings.engine()?;
        let reviews = sources
            .iter()
            .flat_map(Page::output_views)
            .map(|view| reader.review(view))
            .collect::<Result<Vec<_>, _>>()?;
        let text = reviews.iter().map(|review| review.layer().text()).collect();
        Ok(Box::new(Self {
            reviews,
            problem: None,
            settings,
            text,
            index: 0,
            visible: true,
            drafts: BTreeSet::new(),
            state: ReadingState::Ready,
            // A new reading must not inherit the previous text editor's undo history.
            id: egui::Id::unique(("recognized-text", std::time::Instant::now())),
        }))
    }

    pub(in crate::desktop) fn current(&self, workspace: &Workspace) -> bool {
        let mut views = workspace.output_selection();
        self.settings == workspace.scanner.options.export.recognition
            && self.reviews.iter().all(|review| {
                views
                    .next()
                    .is_some_and(|view| view.same_view(review.source()))
            })
            && views.next().is_none()
    }

    pub(in crate::desktop) fn title(&self) -> String {
        let source = self.reviews[self.index].source();
        match source.group() {
            Some(group) => format!("{group}   {}", source.name()),
            None => source.name().to_owned(),
        }
    }

    pub(in crate::desktop) fn busy(&self) -> bool {
        matches!(self.state, ReadingState::Pending | ReadingState::Restoring)
    }

    pub(in crate::desktop) fn applied(&self) -> bool {
        self.reviews
            .iter()
            .any(|review| review.source().corrected_text().is_some())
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
    /// Draft corrections affect only copies until explicitly applied.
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

    pub(in crate::desktop) fn can_open_reading(&self) -> bool {
        self.edits.reading.is_some() || self.worker.is_none() && self.document.page().is_some()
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
            && reading.edited()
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
            && reading.busy()
        {
            reading.state = ReadingState::Failed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scanna::OcrProvider;

    #[test]
    fn reusing_the_review_window_preserves_edits_until_a_successful_replacement() {
        let ctx = egui::Context::default();
        let mut w = Workspace::empty();
        w.receive_test_scan(&ctx);
        w.frame_book();
        w.scanner.options.export.recognition.provider = OcrProvider::Block;
        w.recognize(&ctx);
        w.finish_pending_for_test(&ctx);
        let reading = w.edits.reading.as_ref().unwrap();
        assert_eq!(reading.text.len(), 2);
        assert!(reading.current(&w));
        let original_id = reading.id;
        let reading = w.edits.reading.as_mut().unwrap();
        reading.step(-1);
        assert_eq!(reading.index, 0);
        reading.step(1);
        reading.step(1);
        assert_eq!(reading.index, 1);
        reading.text[1] = "Corrected".into();
        reading.draft_changed();
        reading.visible = false;
        assert!(w.recognized_page().is_none());
        w.recognize(&ctx);
        assert!(w.worker.is_none());
        assert_eq!(w.recognized_page().unwrap().1, "Corrected");
        w.activate_area(1);
        assert!(w.edits.reading.as_ref().unwrap().current(&w));
        w.set_crop([0.75, 0., 1., 1.]);
        assert!(!w.edits.reading.as_ref().unwrap().current(&w));
        w.undo(&ctx);
        assert!(w.edits.reading.as_ref().unwrap().current(&w));
        w.scanner.options.export.recognition.language = "invalid for block".into();
        assert!(!w.edits.reading.as_ref().unwrap().current(&w));
        w.read_selection(&ctx);
        assert!(w.worker.is_none());
        assert!(w.edits.reading.as_ref().unwrap().state == ReadingState::Confirm);
        w.read_selection(&ctx);
        w.finish_pending_for_test(&ctx);
        assert!(w.edits.reading.as_ref().unwrap().state == ReadingState::Failed);
        assert_eq!(w.recognized_page().unwrap().1, "Corrected");
        w.scanner.options.export.recognition.language.clear();
        w.read_selection(&ctx);
        assert!(w.worker.is_none());
        w.read_selection(&ctx);
        w.finish_pending_for_test(&ctx);
        let reading = w.edits.reading.as_ref().unwrap();
        assert!(reading.current(&w));
        assert_ne!(reading.id, original_id);
        assert!(!reading.edited());
        assert_eq!(reading.index, 0);
        assert!(reading.text.iter().all(|text| text != "Corrected"));
    }
}
