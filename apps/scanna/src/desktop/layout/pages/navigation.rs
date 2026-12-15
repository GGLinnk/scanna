//! Jump to a source page without changing the document while a number is being edited.

use crate::desktop::{Workspace, layout, theme};
use eframe::egui::{self, Key, Modifiers};
use scanna::PageNumber;

use super::defaults::{COUNT_INSET, NUMBER_INSET, PAGE_NUMBER_WIDTH};

#[derive(Default)]
pub(in crate::desktop) struct PageNavigation {
    editor: Option<egui::Id>,
    draft: String,
    focus: bool,
    invalid: bool,
}

impl PageNavigation {
    pub(in crate::desktop) fn request_focus(&mut self) {
        self.focus = true;
    }

    pub(in crate::desktop) fn dismissed(&self, ctx: &egui::Context) -> bool {
        self.editor
            .is_some_and(|id| ctx.memory(|memory| memory.had_focus_last_frame(id)))
    }

    pub(in crate::desktop) fn invalid(&self) -> bool {
        self.invalid
    }

    fn set_invalid(&mut self, ctx: &egui::Context, invalid: bool) {
        if self.invalid != invalid {
            self.invalid = invalid;
            // The status bar is painted before the page strip.
            ctx.request_repaint();
        }
    }
}

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let count = workspace.document.pages().len();
    let navigation = &mut workspace.edits.navigation;
    let Some(index) = workspace
        .document
        .selection()
        .filter(|_| active && count > 1)
    else {
        if let Some(id) = navigation.editor.take() {
            ui.memory_mut(|memory| memory.surrender_focus(id));
        }
        navigation.focus = false;
        navigation.set_invalid(ui.ctx(), false);
        ui.label(theme::muted(count.to_string()));
        return;
    };

    let id = ui.make_persistent_id("source-page-number");
    navigation.editor = Some(id);
    let focus = std::mem::take(&mut navigation.focus);
    if focus || !ui.memory(|memory| memory.has_focus(id)) {
        navigation.draft = (index + 1).to_string();
        navigation.set_invalid(ui.ctx(), false);
    }
    let field = theme::field(&mut navigation.draft)
        .id(id)
        .align(egui::Align2::CENTER_CENTER)
        .margin(NUMBER_INSET)
        .return_key(None);
    let response = ui
        .add_sized([PAGE_NUMBER_WIDTH, theme::FIELD_HEIGHT], field)
        .accessible_name("Page number")
        .on_hover_text("Go to page (F6)\nPress Enter to go or Escape to cancel.");
    egui::Frame::NONE.inner_margin(COUNT_INSET).show(ui, |ui| {
        ui.label(theme::muted(format!("of {count}")));
    });
    if focus || response.gained_focus() {
        layout::focus_text(ui, id, 0..navigation.draft.chars().count());
    }
    if response.changed() || response.lost_focus() {
        navigation.set_invalid(ui.ctx(), false);
    }
    if !response.has_focus()
        || !ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
    {
        return;
    }
    let target = navigation
        .draft
        .parse::<PageNumber>()
        .ok()
        .map(PageNumber::index)
        .filter(|&target| target < count);
    navigation.set_invalid(ui.ctx(), target.is_none());
    if let Some(target) = target {
        response.surrender_focus();
        workspace.select(target, ui.ctx());
        workspace.edits.scroll_to_page = true;
    } else {
        layout::focus_text(ui, id, 0..navigation.draft.chars().count());
    }
}
