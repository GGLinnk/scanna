//! A row reserves the tallest control before positioning its first child.

use super::defaults::*;
use eframe::egui::{self, Align, Layout, Ui, vec2};

pub(in crate::desktop) fn action_row<R>(
    ui: &mut Ui,
    content: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), CONTROL_HEIGHT),
        Layout::left_to_right(Align::Center),
        content,
    )
}

pub(in crate::desktop) fn separate_sections(ui: &mut Ui) {
    ui.add_space(SECTION_SPACE);
}
