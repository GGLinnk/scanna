//! A row reserves the tallest control before positioning its first child.

use super::{defaults::*, palette};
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

// Reserve the gap first. A separator must never paint over a row or span another pane.
pub(in crate::desktop) fn separate_tools(ui: &mut Ui) {
    let (slot, _) = ui.allocate_exact_size(
        vec2(SECTION_SPACE, TOOL_DIVIDER_HEIGHT),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    painter.vline(
        painter.round_to_pixel_center(slot.center().x),
        slot.y_range(),
        egui::Stroke::new(
            painter.pixels_per_point().recip(),
            palette(ui.ctx()).divider,
        ),
    );
}

pub(in crate::desktop) fn separate_groups(ui: &mut Ui) {
    group_boundary(ui, GROUP_PADDING);
}

pub(in crate::desktop) fn group_boundary(ui: &mut Ui, vertical_padding: f32) {
    let (slot, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), vertical_padding + vertical_padding),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    painter.hline(
        slot.shrink(GROUP_PADDING).x_range(),
        painter.round_to_pixel_center(slot.center().y),
        egui::Stroke::new(
            painter.pixels_per_point().recip(),
            palette(ui.ctx()).divider,
        ),
    );
}
