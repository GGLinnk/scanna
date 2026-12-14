use eframe::egui::{CursorIcon, Key, PointerButton, Pos2, Rect, Response, Vec2};

use super::{
    crop::{self, Handle},
    detail::Detail,
};

const CANVAS_MARGIN: f32 = 24.0;
const MIN_ZOOM: f32 = 1.0 / 128.0;
const MAX_ZOOM: f32 = 32.0;
const WHEEL_SENSITIVITY: f32 = 0.006;

struct CropDrag {
    handle: Handle,
    origin: Pos2,
    start: Rect,
}

pub(in crate::desktop) struct CanvasView {
    pub(super) editing: bool,
    pub(super) zoom: Option<f32>,
    pub(super) detail: Detail,
    pub(super) grid: Option<eframe::egui::TextureHandle>,
    pan: Vec2,
    crop_drag: Option<CropDrag>,
}

impl Default for CanvasView {
    fn default() -> Self {
        Self {
            editing: true,
            zoom: None,
            detail: Detail::default(),
            grid: None,
            pan: Vec2::ZERO,
            crop_drag: None,
        }
    }
}

impl CanvasView {
    pub(in crate::desktop) fn reset(&mut self) {
        self.fit();
        self.crop_drag = None;
        self.editing = true;
        self.detail.clear();
    }

    pub(in crate::desktop) fn fit(&mut self) {
        self.zoom = None;
        self.pan = Vec2::ZERO;
    }

    pub(super) fn zoom_to(&mut self, current: f32, requested: f32, anchor: Vec2) {
        let next = requested.clamp(MIN_ZOOM.min(current), MAX_ZOOM.max(current));
        self.pan = anchor + (self.pan - anchor) * (next / current);
        self.zoom = Some(next);
    }

    fn geometry(&mut self, canvas: Rect, pixels: Vec2, crop: Rect, density: f32) -> (Rect, f32) {
        let visible = if self.editing { crop::FULL } else { crop };
        let extent = pixels * visible.size();
        let usable = (canvas.size() - Vec2::splat(CANVAS_MARGIN * 2.0)).max(Vec2::splat(1.0));
        let fit = (usable / extent).min_elem() * density;
        let zoom = self.zoom.unwrap_or(fit);
        let full_size = pixels * (zoom / density);
        let max_pan = ((full_size * visible.size() - usable) / 2.0).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-max_pan, max_pan);
        let min = canvas.center() + self.pan - full_size * visible.center().to_vec2();
        (Rect::from_min_size(min, full_size), zoom)
    }

    pub(super) fn interact(
        &mut self,
        response: &Response,
        pixels: Vec2,
        selection: &mut Rect,
        editable: bool,
    ) -> (Rect, f32) {
        let ctx = &response.ctx;
        let density = ctx.pixels_per_point();
        let canvas = response.rect;
        let (image, zoom) = self.geometry(canvas, pixels, *selection, density);
        if !editable {
            self.crop_drag = None;
        }
        let pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos());
        let space = ctx.input(|input| input.key_down(Key::Space));
        if self.editing
            && editable
            && !space
            && response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ctx.input(|input| input.pointer.press_origin())
            && (image.contains(origin)
                || crop::project(image, *selection)
                    .expand(crop::HIT_RADIUS)
                    .contains(origin))
        {
            self.crop_drag = Some(CropDrag {
                handle: Handle::at(
                    origin,
                    crop::project(image, *selection),
                    *selection == crop::FULL,
                ),
                origin: crop::FULL.clamp(crop::normalize(image, origin)),
                start: *selection,
            });
        }
        if let Some(drag) = &self.crop_drag
            && let Some(pointer) = pointer
        {
            *selection = drag.handle.drag(
                drag.start,
                drag.origin,
                crop::normalize(image, pointer),
                Vec2::splat(1.0) / pixels,
            );
        } else if response.dragged() {
            self.pan += response.drag_delta();
        }
        if response.drag_stopped() {
            self.crop_drag = None;
        }

        if response.hovered()
            && self.crop_drag.is_none()
            && let Some(pointer) = pointer
        {
            let factor = ctx.input(|input| {
                input.zoom_delta() * (input.smooth_scroll_delta.y * WHEEL_SENSITIVITY).exp()
            });
            if factor != 1.0 {
                self.zoom_to(zoom, zoom * factor, pointer - canvas.center());
            }
        }
        let cursor = if let Some(drag) = &self.crop_drag {
            drag.handle.cursor()
        } else if response.dragged() {
            CursorIcon::Grabbing
        } else if self.editing
            && editable
            && !space
            && let Some(pointer) = pointer
            && image.expand(crop::HIT_RADIUS).contains(pointer)
        {
            Handle::at(
                pointer,
                crop::project(image, *selection),
                *selection == crop::FULL,
            )
            .cursor()
        } else {
            CursorIcon::Grab
        };
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(cursor);
        }
        self.geometry(canvas, pixels, *selection, density)
    }

    pub(in crate::desktop::layout) fn dragging_crop(&self) -> bool {
        self.crop_drag.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Event, Modifiers, pos2, vec2};

    #[test]
    fn canvas_pointer_drag_updates_crop_before_release_and_wheel_zooms() {
        let ctx = egui::Context::default();
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
        let pixels = vec2(1000.0, 1000.0);
        let mut view = CanvasView::default();
        let mut selection = crop::FULL;
        let origin = pos2(230.0, 130.0);
        let target = pos2(350.0, 240.0);
        let mut frame = |events: Vec<Event>| {
            let input = egui::RawInput {
                screen_rect: Some(canvas),
                events,
                ..Default::default()
            };
            let mut observed = (crop::FULL, 0.0);
            let mut output = ctx.run_ui(input, |ui| {
                let area = ui.interact(
                    canvas,
                    egui::Id::unique("canvas"),
                    egui::Sense::click_and_drag(),
                );
                let (_, scale) = view.interact(&area, pixels, &mut selection, true);
                observed = (selection, scale);
            });
            output.textures_delta.clear();
            observed
        };
        let click = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let (_, fit) = frame(vec![]);
        frame(vec![Event::PointerMoved(origin), click(origin, true)]);
        let (dragged, _) = frame(vec![Event::PointerMoved(target)]);
        assert!(dragged.width() < 0.5 && dragged.height() < 0.5);
        let (released, _) = frame(vec![click(target, false)]);
        assert_eq!(released, dragged);
        let (after_zoom, zoom) = frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Wheel,
            delta: vec2(0.0, 80.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        }]);
        assert_eq!(after_zoom, dragged);
        assert!(zoom > fit);
    }

    #[test]
    fn wheel_zoom_keeps_inspected_pixel_under_pointer() {
        let mut view = CanvasView::default();
        let area = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
        let source = vec2(1000.0, 1000.0);
        let (image, fit) = view.geometry(area, source, crop::FULL, 2.0);
        let pointer = pos2(360.0, 260.0);
        let before = crop::normalize(image, pointer);
        view.zoom_to(fit, fit * 4.0, pointer - area.center());
        let (enlarged, _) = view.geometry(area, source, crop::FULL, 2.0);
        assert!(crop::normalize(enlarged, pointer).distance(before) < 0.0001);
        view.fit();
        assert_eq!(view.geometry(area, source, crop::FULL, 2.0).0, image);
    }

    #[test]
    fn result_mode_fits_only_the_cropped_region() {
        let mut view = CanvasView {
            editing: false,
            ..Default::default()
        };
        let area = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let region = crop::from_bounds([0.25, 0.25, 0.75, 0.5]);
        let (image, _) = view.geometry(area, vec2(400.0, 400.0), region, 1.0);
        let result = crop::project(image, region);
        assert_eq!(result.center(), area.center());
        assert_eq!(result.width(), area.width() - 2.0 * CANVAS_MARGIN);
    }
}
