use super::crop;
use crate::desktop::layout::{MARKER_OFFSET, MARKER_RADIUS};
use crate::desktop::{Workspace, theme};
use eframe::egui::{self, Rect, Stroke, StrokeKind};

const INITIAL: [f32; 4] = [0.25, 0.25, 0.75, 0.75];

pub(super) fn areas(w: &Workspace, scan: bool) -> (&[[f32; 4]], usize) {
    if scan {
        (&w.scanner.options.regions, w.scanner.region)
    } else {
        w.page_areas()
    }
}

fn activate(w: &mut Workspace, scan: bool, index: usize) {
    if scan {
        w.scanner.region = index;
        w.scanner.crop = w.scanner.options.regions[index];
    } else {
        w.activate_area(index);
    }
    w.edits.cropping = false;
    if !w.canvas.editing {
        w.canvas.reset();
    }
}

pub(in crate::desktop::layout) fn can_cycle(w: &Workspace) -> bool {
    let scan = w.show_scan_preview || w.document.page().is_none();
    w.can_frame_areas() && areas(w, scan).0.len() > 1
}

pub(in crate::desktop::layout) fn cycle(w: &mut Workspace) {
    let scan = w.show_scan_preview || w.document.page().is_none();
    let (regions, current) = areas(w, scan);
    if regions.len() > 1 {
        let next = (current + 1) % regions.len();
        activate(w, scan, next);
    }
}

pub(super) fn pick(w: &mut Workspace, scan: bool, image: Rect, position: egui::Pos2) {
    let (regions, current) = areas(w, scan);
    if regions.len() < 2 {
        return;
    }
    let frame = |area: &[f32; 4]| crop::project(image, crop::from_bounds(*area));
    // The numbered handle selects its own area even when the frames overlap.
    let target = regions
        .iter()
        .position(|area| marker(frame(area)).distance(position) <= MARKER_RADIUS)
        .or_else(|| {
            if frame(&regions[current]).contains(position) {
                Some(current)
            } else {
                regions
                    .iter()
                    .position(|area| frame(area).contains(position))
            }
        });
    if let Some(index) = target {
        activate(w, scan, index);
    }
}

fn marker(frame: Rect) -> egui::Pos2 {
    frame.min + egui::Vec2::splat(MARKER_OFFSET).min(frame.size() * 0.5)
}

pub(super) fn active(w: &Workspace, scan: bool) -> Option<Rect> {
    let (regions, selected) = areas(w, scan);
    regions.get(selected).copied().map(crop::from_bounds)
}

pub(super) fn controls(w: &mut Workspace, ui: &mut egui::Ui, scan: bool) {
    let (regions, current) = areas(w, scan);
    let mut list = regions.to_vec();
    let mut selected = current;
    let count = list.len();
    let label = if count > 0 {
        format!("Area {} / {count}", current + 1)
    } else {
        "Areas".to_owned()
    };
    let mut book = false;
    ui.menu_button(label, |ui| {
        theme::menu_list(ui);
        if ui.button("Frame book spread").clicked() {
            book = true;
            ui.close();
        }
        if ui.button("Add crop area").clicked() {
            if list.is_empty() {
                let first = crop::bounds(super::current_crop(w, scan));
                if first == crop::bounds(crop::FULL) {
                    list = scanna::Page::BOOK_SPREAD.to_vec();
                } else {
                    list.extend([first, INITIAL]);
                }
            } else {
                list.push(INITIAL);
            }
            selected = list.len() - 1;
            ui.close();
        }
        if count > 0 {
            theme::separate_groups(ui);
            for index in 0..count {
                if ui
                    .selectable_label(current == index, format!("Edit area {}", index + 1))
                    .clicked()
                {
                    selected = index;
                    ui.close();
                }
            }
            theme::separate_groups(ui);
            if ui.button("Remove active area").clicked() {
                list.remove(current);
                selected = current.saturating_sub(1);
                ui.close();
            }
            if ui.button("Clear areas").clicked() {
                list.clear();
                selected = 0;
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("One output page per area, in numbered order.");
    if book {
        w.frame_book();
    } else if count > 0
        && !scan
        && ui
            .add(theme::quiet("Split"))
            .on_hover_text("Replace the current page with the numbered crops")
            .clicked()
    {
        w.split_areas(ui.ctx());
    } else if regions != list {
        w.set_areas(scan, list, selected);
    } else if current != selected {
        activate(w, scan, selected);
    }
}

pub(super) fn paint(w: &Workspace, painter: &egui::Painter, image: Rect, scan: bool) {
    let (regions, active) = areas(w, scan);
    for (index, &region) in regions.iter().enumerate() {
        let bounds = crop::project(image, crop::from_bounds(region));
        if index != active {
            // Keep the frame visible over both white paper and dark photographs.
            painter.rect_stroke(
                bounds,
                0.,
                Stroke::new(2.5, theme::palette(painter.ctx()).accent_ink),
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                bounds,
                0.,
                Stroke::new(1.5, theme::palette(painter.ctx()).text),
                StrokeKind::Inside,
            );
        }
        let center = marker(bounds);
        painter.circle_filled(
            center,
            MARKER_RADIUS,
            if index == active {
                theme::palette(painter.ctx()).accent
            } else {
                theme::palette(painter.ctx()).text
            },
        );
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            (index + 1).to_string(),
            egui::FontId::monospace(12.),
            theme::palette(painter.ctx()).accent_ink,
        );
    }
}

pub(super) fn coordinates(
    ui: &mut egui::Ui,
    bounds: &mut Rect,
    pixels: egui::Vec2,
    dpi: Option<[f32; 2]>,
) -> bool {
    let key = ui.scope_id().with("millimeters");
    let mut metric = dpi.is_some() && ui.data(|d| d.get_temp(key).unwrap_or(false));
    ui.horizontal(|ui| {
        ui.strong("Crop");
        ui.selectable_value(&mut metric, false, "Pixels");
        if dpi.is_some() {
            ui.selectable_value(&mut metric, true, "mm");
        }
    });
    ui.data_mut(|d| d.insert_temp(key, metric));
    let units = match dpi {
        Some([x, y]) if metric => egui::vec2(25.4 / x, 25.4 / y),
        _ => egui::Vec2::splat(1.),
    };
    let mut origin = (bounds.min.to_vec2() * pixels).round();
    let mut size = ((bounds.max.to_vec2() * pixels).round() - origin).max(egui::Vec2::splat(1.));
    let mut changed = false;
    egui::Grid::new("crop-dimensions")
        .num_columns(2)
        .show(ui, |ui| {
            for (label, axis, dimension) in [
                ("Left", 0, false),
                ("Top", 1, false),
                ("Width", 0, true),
                ("Height", 1, true),
            ] {
                let (value, min, max) = if dimension {
                    (&mut size[axis], 1., pixels[axis] - origin[axis])
                } else {
                    (&mut origin[axis], 0., pixels[axis] - size[axis])
                };
                let scale = units[axis];
                let mut display = *value * scale;
                let name = ui.label(label);
                if ui
                    .add(
                        egui::DragValue::new(&mut display)
                            .range(min * scale..=max.max(min) * scale)
                            .speed(if metric { 0.1 } else { 1. })
                            .max_decimals(if metric { 2 } else { 0 }),
                    )
                    .labelled_by(name.id)
                    .changed()
                {
                    *value = (display / scale).round().clamp(min, max.max(min));
                    changed = true;
                }
                ui.end_row();
            }
        });
    if changed {
        *bounds = Rect::from_min_size((origin / pixels).to_pos2(), size / pixels);
        bounds.max = bounds.max.min(egui::pos2(1., 1.));
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_an_area_keeps_zoom_geometry_and_reading_order() {
        let image = Rect::from_min_size(egui::pos2(-44., 34.), egui::vec2(260., 160.));
        let positions = [image.left_center(), image.right_center()];
        let ctx = egui::Context::default();
        for scan in [false, true] {
            let mut w = Workspace::empty();
            w.receive_test_scan(&ctx);
            let frames = scanna::Page::BOOK_SPREAD;
            w.set_areas(scan, frames.to_vec(), 0);
            let steps = w.edits.history.len();
            w.canvas.zoom = Some(2.);
            for i in [1, 0, 1] {
                pick(&mut w, scan, image, positions[i]);
                assert_eq!(areas(&w, scan), (frames.as_slice(), i));
                assert_eq!(w.canvas.zoom, Some(2.));
                assert_eq!(w.edits.history.len(), steps);
                if scan {
                    assert_eq!(w.scanner.crop, frames[i]);
                }
            }
            pick(&mut w, scan, image, egui::pos2(800., 400.));
            assert_eq!(areas(&w, scan).1, 1);
            let nested = [[0., 0., 1., 1.], [0.2, 0.3, 0.72, 0.85]];
            w.set_areas(scan, nested.to_vec(), 0);
            let inner = crop::project(image, crop::from_bounds(nested[1]));
            pick(&mut w, scan, image, marker(inner));
            assert_eq!(areas(&w, scan), (nested.as_slice(), 1));
        }
    }
}
