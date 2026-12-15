mod histogram;
pub(in crate::desktop) use histogram::HistogramWindow;
mod analysis;
pub(in crate::desktop) use analysis::{Analysis, Models};
mod auxiliary;
mod protection;
pub(in crate::desktop) use protection::Protection;
mod files;
use auxiliary::auxiliary;
pub(in crate::desktop) use auxiliary::focus;
pub(in crate::desktop) use files::{FileMode, FilePicker};
mod chrome;
mod existing_groups;
mod menu;
mod pages;
pub(in crate::desktop) use menu::{MenuState, handle_menu};
pub(in crate::desktop) use pages::{GroupFinder, MoveDraft, PageNavigation};
mod peripherals;
pub(in crate::desktop) use peripherals::{AreaDraft, PRINT_WINDOW};
mod preview;
#[cfg(test)]
mod tests;
mod tools;

use eframe::egui;

use super::{Workspace, theme};

pub(super) use preview::CanvasView;

mod defaults;
pub(in crate::desktop) use defaults::READING_WINDOW;
use defaults::*;

// Before a child draws, only viewport memory knows about its open combo boxes.
// Later in the pass, include menus whose open state belongs to their caller.
pub(in crate::desktop) fn popup_open(ctx: &egui::Context) -> bool {
    egui::Popup::is_any_open(ctx) || ctx.any_popup_open()
}

pub(super) fn alt_shortcut(ui: &egui::Ui, key: egui::Key) -> bool {
    ui.is_enabled()
        && !popup_open(ui.ctx())
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::ALT, key))
}

fn focus_text(ui: &egui::Ui, editor: egui::Id, span: std::ops::Range<usize>) {
    use egui::text::{CCursor, CCursorRange};
    ui.memory_mut(|memory| memory.request_focus(editor));
    let mut state = egui::TextEdit::load_state(ui.ctx(), editor).unwrap_or_default();
    let range = CCursorRange::two(CCursor::new(span.start), CCursor::new(span.end));
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), editor);
}

// A radio group owns all four arrow keys. Tab still moves to the next control.
fn radio_navigation(ui: &egui::Ui, controls: &[egui::Response]) -> Option<usize> {
    use egui::{Key, Modifiers};

    if !ui.is_enabled() || popup_open(ui.ctx()) {
        return None;
    }
    let current = controls.iter().position(egui::Response::has_focus)?;
    let next = ui.input_mut(|input| {
        if input.modifiers.any() {
            return None;
        }
        let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
        if pressed(Key::ArrowLeft) || pressed(Key::ArrowUp) {
            Some((current + controls.len() - 1) % controls.len())
        } else if pressed(Key::ArrowRight) || pressed(Key::ArrowDown) {
            Some((current + 1) % controls.len())
        } else {
            None
        }
    })?;
    // egui queues an arrow move before the group consumes the key.
    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    controls[next].request_focus();
    Some(next)
}

// Center the selected row when possible. Asking for an offset past the last
// full viewport triggers the scroll area's overscroll animation on every End.
fn centered_row_offset(row: usize, count: usize, height: f32, spacing: f32) -> f32 {
    let stride = theme::FIELD_HEIGHT + spacing;
    let limit = (count as f32 * stride - spacing - height).max(0.);
    let middle = f32::midpoint(0., height - theme::FIELD_HEIGHT);
    (row as f32 * stride - middle).clamp(0., limit)
}

// A bottom panel starts at its previous height. Reflow once when its contents change height.
fn bottom_panel(ui: &mut egui::Ui, panel: egui::Panel, draw: impl FnOnce(&mut egui::Ui)) {
    let edge = ui.available_rect_before_wrap().bottom();
    let shown = panel.show_separator_line(false).show(ui, draw);
    if (shown.response.rect.bottom() - edge).abs() > 0.5 && ui.ctx().current_pass_index() == 0 {
        ui.ctx().request_discard("Bottom panel height changed");
    }
}

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui) {
    workspace.refresh_scan(ui.ctx());
    let active = workspace.worker.is_none();
    egui::Panel::top("title-bar")
        .show_separator_line(false)
        .exact_size(TITLE_HEIGHT)
        .frame(egui::Frame::new().fill(theme::palette(ui.ctx()).title))
        .show(ui, |ui| {
            ui.set_height(TITLE_HEIGHT);
            menu::draw(workspace, ui);
        });
    let roomy = ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT;
    let header = if roomy { ROOMY_MARGIN } else { HEADER_MARGIN };
    egui::Panel::top("toolbar")
        .show_separator_line(false)
        .frame(theme::bar(ui.ctx(), header).fill(theme::palette(ui.ctx()).surface))
        .show(ui, |ui| chrome::toolbar(workspace, ui, active));
    let status = theme::bar(ui.ctx(), STATUS_MARGIN).fill(theme::palette(ui.ctx()).title);
    bottom_panel(ui, egui::Panel::bottom("status").frame(status), |ui| {
        chrome::status(workspace, ui)
    });
    let narrow = ui.available_width() < COMPACT_WINDOW_WIDTH;
    let scanner_width = if narrow {
        NARROW_SCANNER_WIDTH
    } else {
        SCANNER_WIDTH
    };
    let max_width =
        (ui.available_width() - MIN_PREVIEW_WIDTH).clamp(COMPACT_SCANNER_WIDTH, MAX_SCANNER_WIDTH);
    egui::Panel::left(("scan-controls", narrow))
        .show_separator_line(true)
        .default_size(scanner_width)
        .size_range(COMPACT_SCANNER_WIDTH..=max_width)
        .frame(if roomy {
            theme::panel(ui.ctx()).inner_margin(WORKSPACE_GUTTER)
        } else {
            theme::panel(ui.ctx())
        })
        .show(ui, |ui| peripherals::scan::draw(workspace, ui));
    let margin = if roomy { ROOMY_MARGIN } else { STRIP_MARGIN };
    let strip = egui::Panel::bottom("document-pages").frame(theme::bar(ui.ctx(), margin));
    bottom_panel(ui, strip, |ui| pages::draw(workspace, ui, active));
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::palette(ui.ctx()).background)
                .inner_margin(if roomy {
                    WORKSPACE_GUTTER
                } else {
                    theme::PADDING
                }),
        )
        .show(ui, |ui| preview::draw(workspace, ui, active));
    chrome::dialogs(workspace, ui);
    tools::dialogs(workspace, ui);
    pages::selection(workspace, ui);
    pages::finder(workspace, ui);
    pages::placement(workspace, ui);
    pages::grouping(workspace, ui);
    protection::draw(workspace, ui);
    analysis::draw(workspace, ui);
    histogram::draw(workspace, ui);
    peripherals::draw(workspace, ui);
    workspace.poll_files(ui);
}
