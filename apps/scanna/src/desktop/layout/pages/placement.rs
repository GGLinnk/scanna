use super::defaults::{MOVE_SIZE, MOVE_WINDOW};
use crate::desktop::{Workspace, layout, theme};
use eframe::egui::{self, Key, Modifiers};
use scanna::{Page, PageMove, PageNumber, PageSelection};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Before,
    After,
}

pub(in crate::desktop) struct MoveDraft {
    pages: Vec<Page>,
    selection: PageSelection,
    side: Side,
    number: String,
}

impl MoveDraft {
    fn capture(workspace: &Workspace) -> Option<Self> {
        let selection = workspace.group_selection()?;
        let pages = workspace.document.pages().to_vec();
        Some(Self {
            pages,
            selection,
            side: Side::Before,
            number: String::new(),
        })
    }

    fn matches(&self, workspace: &Workspace) -> bool {
        let pages = workspace.document.pages();
        workspace.group_selection().as_ref() == Some(&self.selection)
            && pages.len() == self.pages.len()
            && pages
                .iter()
                .zip(&self.pages)
                .all(|(page, original)| page.same_view(original))
    }

    fn preview(&self) -> Result<(PageMove, PageSelection), &'static str> {
        let number = self
            .number
            .parse::<PageNumber>()
            .map_err(|_| "Enter a positive page number.")?;
        let movement = match self.side {
            Side::Before => PageMove::Before(number),
            Side::After => PageMove::After(number),
        };
        let next = self
            .selection
            .preview_move(&self.pages, movement)
            .map_err(|_| "That page is outside the document.")?;
        if next == self.selection {
            if self
                .selection
                .indices(&self.pages)
                .is_ok_and(|mut pages| pages.any(|i| i == number.index()))
            {
                return Err("Choose a page outside the selection.");
            }
            return Err("The pages are already in that position.");
        }
        Ok((movement, next))
    }
}

impl Workspace {
    pub(in crate::desktop::layout) fn open_move(&mut self, ctx: &egui::Context) {
        if self.move_draft.is_some() {
            layout::focus(ctx, MOVE_WINDOW);
        } else {
            self.move_draft = MoveDraft::capture(self);
        }
    }

    pub(in crate::desktop::layout) fn can_place_pages(&self) -> bool {
        self.worker.is_none()
            && self.document.selection().is_some()
            && self.document.pages().len() > self.edits.marked.len().max(1)
    }
}

pub(in crate::desktop::layout) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(mut draft) = workspace.move_draft.take() else {
        return;
    };
    let mut done = false;
    let close = layout::auxiliary(parent, MOVE_WINDOW, MOVE_SIZE, |ui| {
        done = content(workspace, ui, &mut draft);
    });
    if !close && !done {
        workspace.move_draft = Some(draft);
    }
}

fn destination(ui: &mut egui::Ui, draft: &mut MoveDraft) -> egui::Response {
    let label = ui
        .horizontal(|ui| {
            let label = ui.label(theme::emphasis("Destination page"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = format!("Selected  {}", draft.selection);
                ui.add(egui::Label::new(theme::muted(&text)).truncate())
                    .on_hover_text(text);
            });
            label.id
        })
        .inner;
    let shortcut = ui.input_mut(|input| {
        if input.consume_key(Modifiers::ALT, Key::B) {
            Some(Side::Before)
        } else if input.consume_key(Modifiers::ALT, Key::A) {
            Some(Side::After)
        } else {
            None
        }
    });
    if let Some(side) = shortcut {
        draft.side = side;
    }
    theme::action_row(ui, |ui| {
        ui.spacing_mut().icon_spacing = theme::ITEM_SPACE;
        let before = ui.radio_value(
            &mut draft.side,
            Side::Before,
            theme::cue(ui, "Before", Key::B),
        );
        ui.add_space(theme::SECTION_SPACE);
        let after = ui.radio_value(
            &mut draft.side,
            Side::After,
            theme::cue(ui, "After", Key::A),
        );
        ui.add_space(theme::SECTION_SPACE);
        let count = format!("of {}", draft.pages.len());
        let width =
            ui.available_width() - theme::label_width(ui, &count) - ui.spacing().item_spacing.x;
        let field = ui
            .add_sized(
                [width, theme::FIELD_HEIGHT],
                theme::field(&mut draft.number).hint_text("Page number"),
            )
            .labelled_by(label);
        ui.label(count);
        if shortcut.is_some() || before.clicked() || after.clicked() {
            field.request_focus();
        }
        field
    })
    .inner
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, draft: &mut MoveDraft) -> bool {
    let field = destination(ui, draft);
    let stale = !draft.matches(workspace);
    let mut submit = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if ui.ctx().memory(|memory| memory.focused().is_none()) {
        field.request_focus();
    }
    let preview = if stale {
        Err("The document or selection changed.")
    } else {
        draft.preview()
    };
    let ready = preview.is_ok() && workspace.worker.is_none();
    match &preview {
        Ok((_, next)) => theme::feedback(ui, &format!("New positions  {next}"), None),
        Err(_) if !stale && draft.number.trim().is_empty() => {
            theme::feedback(ui, "Choose a page outside the selection.", None)
        }
        Err(message) => theme::feedback(ui, "", Some(message)),
    };
    let mut cancel = false;
    let mut update = false;
    ui.add_space((ui.available_height() - theme::CONTROL_HEIGHT).max(0.));
    theme::action_row(ui, |ui| {
        if stale && workspace.can_place_pages() {
            update = ui
                .add(theme::quiet(theme::cue(ui, "Use current", Key::U)))
                .clicked()
                || ui.input_mut(|input| input.consume_key(Modifiers::ALT, Key::U));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            submit |= ui.add_enabled(ready, theme::primary(ui, "Move")).clicked();
            cancel = ui.add(theme::quiet("Cancel")).clicked();
        });
    });
    if update && let Some(mut current) = MoveDraft::capture(workspace) {
        current.side = draft.side;
        *draft = current;
        field.request_focus();
        return false;
    }
    if cancel || !submit || !ready {
        return cancel;
    }
    if let Ok((movement, _)) = preview {
        workspace.move_selected(movement, ui.ctx());
        return true;
    }
    false
}
