use crate::desktop::theme;
use eframe::egui::{
    self, CursorIcon, Rect, ResizeDirection, Sense, Stroke, StrokeKind, Vec2, ViewportCommand, vec2,
};

const CONTROL_WIDTH: f32 = 44.;
const ICON_SIZE: f32 = 11.;
const RESIZE_EDGE: f32 = 5.;
const CORNER: f32 = 10.;

pub(in crate::desktop::layout) fn controls(ui: &mut egui::Ui, caption: Option<String>) -> bool {
    let mut close = false;
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let buttons = [
        "Minimize",
        if maximized { "Restore" } else { "Maximize" },
        "Close",
    ];
    let drag_width = (ui.available_width()
        - buttons.len() as f32 * (CONTROL_WIDTH + ui.spacing().item_spacing.x))
        .max(0.);
    let (drag, response) = ui.allocate_exact_size(
        vec2(drag_width, ui.available_height()),
        Sense::click_and_drag(),
    );
    if let Some(title) = caption {
        let galley = ui.painter().layout_no_wrap(
            title,
            egui::FontId::proportional(13.),
            theme::palette(ui.ctx()).muted,
        );
        if galley.size().x < drag_width {
            ui.painter().galley(
                drag.center() - galley.size() * 0.5,
                galley,
                theme::palette(ui.ctx()).muted,
            );
        }
    }
    if response.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    for (index, label) in buttons.iter().enumerate() {
        let (rect, response) =
            ui.allocate_exact_size(vec2(CONTROL_WIDTH, ui.available_height()), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *label));
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(
                rect,
                0.,
                if index == 2 {
                    egui::Color32::from_rgb(181, 54, 71)
                } else {
                    theme::palette(ui.ctx()).surface
                },
            );
        }
        let stroke = Stroke::new(1.3, theme::palette(ui.ctx()).text);
        let icon = Rect::from_center_size(rect.center(), Vec2::splat(ICON_SIZE));
        let command = match index {
            0 => {
                ui.painter().hline(icon.x_range(), icon.center().y, stroke);
                ViewportCommand::Minimized(true)
            }
            1 => {
                if maximized {
                    ui.painter().rect_stroke(
                        icon.translate(vec2(1., -1.)).shrink(1.),
                        1.,
                        stroke,
                        StrokeKind::Inside,
                    );
                    ui.painter().rect(
                        icon.translate(vec2(-1., 1.)).shrink(1.),
                        1.,
                        theme::palette(ui.ctx()).panel,
                        stroke,
                        StrokeKind::Inside,
                    );
                } else {
                    ui.painter()
                        .rect_stroke(icon, 1., stroke, StrokeKind::Inside);
                }
                ViewportCommand::Maximized(!maximized)
            }
            _ => {
                ui.painter()
                    .line_segment([icon.left_top(), icon.right_bottom()], stroke);
                ui.painter()
                    .line_segment([icon.left_bottom(), icon.right_top()], stroke);
                ViewportCommand::Close
            }
        };
        if response.on_hover_text(*label).clicked() {
            if index == 2 {
                close = true;
            } else {
                ui.ctx().send_viewport_cmd(command);
            }
        }
    }
    close
}

pub(in crate::desktop::layout) fn resize(ui: &egui::Ui) {
    let ctx = ui.ctx();
    if ctx.input(|i| {
        i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
    }) {
        return;
    }
    let Some(point) = ctx.pointer_hover_pos() else {
        return;
    };
    let frame = ctx.viewport_rect();
    let x = (point.x - frame.left()).min(frame.right() - point.x);
    let y = (point.y - frame.top()).min(frame.bottom() - point.y);
    if x.min(y) > RESIZE_EDGE {
        return;
    }
    let left = point.x < frame.center().x;
    let top = point.y < frame.center().y;
    let (edge, cursor) = match (x < CORNER, y < CORNER, left, top) {
        (true, true, true, true) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (true, true, false, true) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (true, true, true, false) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (true, true, false, false) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        (true, _, true, _) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (true, _, false, _) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (_, _, _, true) => (ResizeDirection::North, CursorIcon::ResizeVertical),
        (_, _, _, false) => (ResizeDirection::South, CursorIcon::ResizeVertical),
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(edge));
    }
}
