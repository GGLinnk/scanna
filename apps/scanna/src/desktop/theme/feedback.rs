//! Keep a field's target, recovery action and neighbours stationary through validation.

use super::{defaults::*, muted, palette};
#[cfg(test)]
mod tests;
use eframe::egui::{self, Align2, FontId, Label, Sense, Stroke, Tooltip, Ui, Vec2};

/// Reserve the same space when a valid field has no explanation to show.
pub(in crate::desktop) fn info(ui: &mut Ui, message: Option<&str>) -> egui::Response {
    let sense = if message.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (slot, response) = ui.allocate_exact_size(Vec2::splat(FIELD_HEIGHT), sense);
    let Some(message) = message else {
        return response;
    };
    let colors = palette(ui.ctx());
    let highlighted = response.hovered() || response.has_focus();
    let center = slot.center();
    if highlighted {
        ui.painter()
            .rect_filled(slot, RADIUS, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let ink = colors.error;
    ui.painter()
        .circle_stroke(center, INFO_RADIUS, Stroke::new(INDICATOR_WEIGHT, ink));
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        "i",
        FontId::new(READING, egui::FontFamily::Name(SEMIBOLD.into())),
        ink,
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), message));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
        node.set_live_atomic();
    });
    let bubble = response.id.with("explanation");
    let previous = ui.data_mut(|data| {
        let last = data.get_temp::<egui::Rect>(bubble);
        data.remove::<egui::Rect>(bubble);
        last
    });
    let reading = previous.is_some_and(|rect| {
        ui.input(|input| {
            input
                .pointer
                .hover_pos()
                .is_some_and(|point| rect.contains(point))
        })
    });
    if (highlighted
        || reading
        || response.clicked()
        || Tooltip::should_show_tooltip(&response, true))
        && let Some(shown) = Tooltip::for_widget(&response)
            .gap(0.)
            .accessible_name(message)
            .show(|ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.add(Label::new(message).wrap().selectable(true));
                });
            })
    {
        ui.data_mut(|data| data.insert_temp(bubble, shown.response.rect));
    }
    response
}

/// Give explanatory text one line. Keep the full diagnostic available by pointer and keyboard.
pub(in crate::desktop) fn feedback(ui: &mut Ui, hint: &str, error: Option<&str>) {
    super::action_row(ui, |ui| {
        if let Some(message) = error {
            info(ui, Some(message));
        } else if !hint.is_empty() {
            ui.add(Label::new(muted(hint)).truncate());
        }
    });
}
