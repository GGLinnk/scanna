//! A row reserves the tallest control before positioning its first child.

use super::{defaults::*, palette};
use eframe::egui::{self, Align, Layout, Sense, Stroke, Ui, vec2};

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

pub(in crate::desktop) fn separate_tools(ui: &mut Ui) {
    let (slot, _) = ui.allocate_exact_size(vec2(ACTION_PADDING, RULE_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.vline(
        painter.round_to_pixel_center(slot.center().x),
        slot.y_range(),
        Stroke::new(
            painter.pixels_per_point().recip(),
            palette(ui.ctx()).divider,
        ),
    );
}

pub(in crate::desktop) fn separate_sections(ui: &mut Ui) {
    ui.add_space(SECTION_SPACE);
}
