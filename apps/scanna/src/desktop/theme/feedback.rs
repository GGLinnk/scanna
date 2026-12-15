//! Keep a field's target, recovery action and neighbours stationary through validation.

use super::{defaults::*, muted, palette};
#[cfg(test)]
mod tests;
use eframe::egui::{self, Align2, FontId, Label, Sense, Stroke, Tooltip, Ui, Vec2};

#[derive(Clone, Copy)]
struct Explanation {
    target: egui::Id,
    content: egui::Id,
    focus: Option<egui::Id>,
}

fn active(ctx: &egui::Context) -> egui::Id {
    ctx.viewport_id().0.with("active-explanation")
}

/// Route Escape to the visible explanation before a window close or scanner cancellation.
pub(in crate::desktop) fn dismiss_info(ctx: &egui::Context) -> bool {
    if !ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        return false;
    }
    let key = active(ctx);
    let Some(shown) = ctx.data(|data| data.get_temp::<Explanation>(key)) else {
        return false;
    };
    if !Tooltip::was_tooltip_open_last_frame(ctx, shown.target)
        || !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        return false;
    }
    ctx.data_mut(|data| {
        data.remove::<Explanation>(key);
        data.remove::<egui::Rect>(key.with(shown.target).with("explanation"));
        data.insert_temp(key.with(shown.target).with("dismissed"), shown.content);
    });
    // egui relinquishes keyboard focus at the start of the Escape frame.
    if let Some(id) = shown.focus {
        ctx.memory_mut(|memory| {
            if memory.focused().is_none() && memory.had_focus_last_frame(id) {
                memory.request_focus(id);
            }
        });
    }
    true
}

/// Reserve the same space when a valid field has no explanation to show.
pub(in crate::desktop) fn info(ui: &mut Ui, message: Option<&str>) -> egui::Response {
    let sense = if message.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (slot, response) = ui.allocate_exact_size(Vec2::splat(FIELD_HEIGHT), sense);
    let key = active(ui.ctx());
    let target = key.with(response.id);
    let dismissed = target.with("dismissed");
    let Some(message) = message else {
        ui.data_mut(|data| data.remove::<egui::Id>(dismissed));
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
    let content = response.id.with(message);
    if let Some(hidden) = ui.data(|data| data.get_temp::<egui::Id>(dismissed)) {
        let hold = hidden == content && !response.clicked();
        if !hold || !highlighted {
            ui.data_mut(|data| data.remove::<egui::Id>(dismissed));
        }
        if hold {
            return response;
        }
    }
    let bubble = target.with("explanation");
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
        // The target already announces the correction. Its visual tooltip and text
        // must not inherit that live region and repeat it when focus arrives.
        ui.ctx()
            .accesskit_node_builder(shown.response.layer_id.id, |node| {
                node.set_live(egui::accesskit::Live::Off);
            });
        let explanation = Explanation {
            target: response.id,
            content,
            focus: ui.memory(|memory| memory.focused()),
        };
        ui.data_mut(|data| {
            data.insert_temp(bubble, shown.response.rect);
            data.insert_temp(key, explanation);
        });
    }
    response
}

/// Attach the correction to the field and reserve a separate focusable information target.
pub(in crate::desktop) fn field_issue(ui: &mut Ui, field: &egui::Response, message: Option<&str>) {
    let target = info(ui, message);
    if let Some(message) = message {
        ui.ctx().accesskit_node_builder(field.id, |node| {
            node.set_invalid(egui::accesskit::Invalid::True);
            node.set_description(message);
        });
        // Focused fields announce description changes and focused targets announce their label.
        if field.has_focus() || target.has_focus() {
            ui.ctx().accesskit_node_builder(target.id, |node| {
                node.set_live(egui::accesskit::Live::Off);
            });
        }
    }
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
