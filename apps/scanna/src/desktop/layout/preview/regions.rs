use super::crop;
use crate::desktop::{Workspace, theme};
use eframe::egui::{self, Rect, Stroke, StrokeKind};

const BOOK: [[f32; 4]; 2] = [[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
const INITIAL: [f32; 4] = [0.25, 0.25, 0.75, 0.75];

fn areas(w: &Workspace, scan: bool) -> (&[[f32; 4]], usize) {
    if scan {
        (&w.scanner.options.regions, w.scanner.region)
    } else {
        (&w.edits.page_regions, w.edits.page_region)
    }
}

pub(super) fn active(w: &Workspace, scan: bool) -> Option<Rect> {
    let (regions, selected) = areas(w, scan);
    regions.get(selected).copied().map(crop::from_bounds)
}

fn set(w: &mut Workspace, scan: bool, regions: Vec<[f32; 4]>, selected: usize) {
    if scan {
        w.scanner.use_regions(regions, selected);
    } else {
        w.edits.page_region = selected.min(regions.len().saturating_sub(1));
        w.edits.page_regions = regions;
    }
    w.canvas.editing = true;
    w.canvas.fit();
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
    let mut apply = false;
    ui.menu_button(label, |ui| {
        if ui.button("Split book spread").clicked() {
            list = BOOK.to_vec();
            selected = 0;
            ui.close();
        }
        if ui.button("Add crop area").clicked() {
            if list.is_empty() {
                let first = crop::bounds(super::current_crop(w, scan));
                if first == crop::bounds(crop::FULL) {
                    list = BOOK.to_vec();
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
            ui.separator();
            for index in 0..count {
                if ui
                    .selectable_label(current == index, format!("Edit area {}", index + 1))
                    .clicked()
                {
                    selected = index;
                    ui.close();
                }
            }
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
    if count > 0
        && !scan
        && ui
            .add(theme::quiet("Split"))
            .on_hover_text("Replace this page with the numbered crops")
            .clicked()
    {
        apply = true;
    }
    if apply {
        let Some(index) = w.document.selection() else {
            return;
        };
        if let Some(page) = w.document.page()
            && let Ok(pages) = page.regions(&list)
        {
            w.checkpoint();
            w.document.remove();
            w.document.insert(index, pages);
            w.changed(ui.ctx());
        }
    } else if current != selected || regions != list {
        set(w, scan, list, selected);
    }
}

pub(super) fn paint(w: &Workspace, painter: &egui::Painter, image: Rect, scan: bool) {
    let (regions, active) = areas(w, scan);
    for (index, &region) in regions.iter().enumerate() {
        let bounds = crop::project(image, crop::from_bounds(region));
        if index != active {
            painter.rect_stroke(
                bounds,
                0.,
                Stroke::new(1.5, theme::palette(painter.ctx()).text),
                StrokeKind::Inside,
            );
        }
        let center = bounds.min + egui::vec2(16., 16.);
        painter.circle_filled(
            center,
            10.,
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
