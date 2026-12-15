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
}

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let incoming = workspace
        .worker
        .as_ref()
        .filter(|worker| worker.received() > 0);
    let count = incoming.map_or_else(
        || workspace.document.pages().len(),
        |worker| worker.received(),
    );
    let navigation = &mut workspace.edits.navigation;
    let current = if let Some(worker) = incoming {
        worker.review.position().map(PageNumber::index)
    } else {
        workspace
            .document
            .selection()
            .filter(|_| active && count > 1)
    };
    let Some(index) = current else {
        if let Some(id) = navigation.editor.take() {
            ui.memory_mut(|memory| memory.surrender_focus(id));
        }
        navigation.focus = false;
        navigation.invalid = false;
        ui.label(theme::muted(count.to_string()));
        return;
    };

    let side = incoming.is_some();
    let label = if side { "Side number" } else { "Page number" };
    let id = ui.make_persistent_id(label);
    let info = ui.next_auto_id().with("error-focus");
    let reading = ui
        .data(|data| data.get_temp::<egui::Id>(info))
        .is_some_and(|id| ui.memory(|m| m.has_focus(id)));
    navigation.editor = Some(id);
    let focus = std::mem::take(&mut navigation.focus);
    if focus || (!reading && !ui.memory(|memory| memory.has_focus(id))) {
        navigation.draft = (index + 1).to_string();
        navigation.invalid = false;
    }
    let field = theme::field(&mut navigation.draft)
        .id(id)
        .align(egui::Align2::CENTER_CENTER)
        .margin(NUMBER_INSET)
        .return_key(None);
    let response = ui
        .add_sized([PAGE_NUMBER_WIDTH, theme::FIELD_HEIGHT], field)
        .accessible_name(label)
        .on_hover_text(if side {
            "Inspect a received side. Press Enter to open or Escape to cancel."
        } else {
            "Go to page. Press Enter to open or Escape to cancel."
        });
    egui::Frame::NONE.inner_margin(COUNT_INSET).show(ui, |ui| {
        if side {
            ui.set_min_width(theme::label_width(ui, &format!("of {}", u32::MAX)));
        }
        ui.label(theme::muted(format!("of {count}")));
    });
    if focus || response.gained_focus() {
        layout::focus_text(ui, id, 0..navigation.draft.chars().count());
    }
    // Tab gives focus to the next interactive widget as it is drawn. Keep the
    // explanation available through that transfer and clear it on the next edit.
    if response.changed() {
        navigation.invalid = false;
    }
    if response.has_focus() && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
    {
        let target = navigation
            .draft
            .parse::<PageNumber>()
            .ok()
            .filter(|target| target.index() < count);
        navigation.invalid = target.is_none();
        if let Some(target) = target {
            response.surrender_focus();
            if side && let Some(worker) = workspace.worker.as_mut() {
                worker.inspect(Some(target), ui.ctx());
            } else {
                workspace.select(target.index(), ui.ctx());
                workspace.edits.scroll_to_page = true;
            }
        } else {
            layout::focus_text(ui, id, 0..navigation.draft.chars().count());
        }
    }
    let issue = workspace.edits.navigation.invalid.then(|| {
        let noun = if side { "side" } else { "page" };
        format!("Enter a {noun} number from 1 to {count}.")
    });
    let indicator = theme::info(ui, issue.as_deref());
    ui.data_mut(|data| data.insert_temp(info, indicator.id));
}
