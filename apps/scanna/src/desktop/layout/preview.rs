mod crop;
mod detail;
mod regions;
mod view;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Rect, RichText, Stroke, StrokeKind,
    TextureHandle, Vec2, vec2,
};

use crate::{
    desktop::{Workspace, theme},
    document::PaperFormat,
};

pub(in crate::desktop) use view::CanvasView;

const FOOTER_HEIGHT: f32 = 34.0;
const ZOOM_STEP: f32 = 1.25;
const GRID_PITCH: usize = 24;
const CUSTOM_STEP_MM: f32 = 0.1;

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    ui.horizontal(|ui| {
        ui.heading("Preview");
        if let Some(index) = workspace.document.selection() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::tab(
                    ui,
                    !workspace.show_scan_preview,
                    &format!("Page {}", index + 1),
                )
                .clicked()
                {
                    workspace.show_scanner_preview(false);
                }
                if theme::tab(ui, workspace.show_scan_preview, "Scanner bed").clicked() {
                    workspace.show_scanner_preview(true);
                }
            });
        }
    });

    let scan = workspace.show_scan_preview || workspace.document.page().is_none();
    let editable = active
        && (!scan
            || workspace.scanner.cancel.is_none() && workspace.scanner.series_pages().is_none());
    let texture = if scan {
        workspace.scanner.preview_texture()
    } else {
        workspace.preview.as_ref()
    }
    .cloned();
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(editable, |ui| paper_control(workspace, ui));
        ui.separator();
        for (editing, label, hint) in [
            (
                true,
                "Crop",
                "Drag the frame to move it or its edges to resize. Hold Space and drag to pan.",
            ),
            (
                false,
                "Result",
                "View the cropped page. Drag to pan and scroll to zoom.",
            ),
        ] {
            let selected = workspace.canvas.editing == editing;
            if ui
                .add_enabled(texture.is_some(), egui::Button::selectable(selected, label))
                .on_hover_text(hint)
                .clicked()
                && !selected
            {
                workspace.canvas.editing = editing;
                workspace.canvas.fit();
            }
        }
        let bounds = current_crop(workspace, scan);
        if ui
            .add_enabled(
                editable && texture.is_some() && bounds != crop::FULL,
                theme::quiet("Reset crop"),
            )
            .on_hover_text("Restore the full image area")
            .clicked()
        {
            workspace.edits.cropping = false;
            workspace.set_crop(crop::bounds(crop::FULL));
        }
        ui.add_enabled_ui(editable && texture.is_some(), |ui| {
            regions::controls(workspace, ui, scan)
        });
    });
    let mut selection = current_crop(workspace, scan);
    let height = (ui.available_height() - FOOTER_HEIGHT - ui.spacing().item_spacing.y).max(1.0);
    let (canvas, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(canvas);
    let dropping = active && ui.input(|input| !input.raw.hovered_files.is_empty());
    backdrop(&painter, canvas, dropping, &mut workspace.canvas.grid);
    let mut zoom = None;
    let mut dimensions = None;
    if let Some(texture) = texture {
        let pixels = source_pixels(workspace, scan, &texture);
        let original = selection;
        let (image, scale) = workspace
            .canvas
            .interact(&response, pixels, &mut selection, editable);
        if !workspace.canvas.dragging_crop() && !response.drag_stopped() {
            workspace.edits.cropping = false;
        }
        if selection != original {
            workspace.set_crop(crop::bounds(selection));
            selection = current_crop(workspace, scan);
        }
        let selected = crop::project(image, selection);
        let page_rect = if workspace.canvas.editing {
            image
        } else {
            selected
        };
        let visible = canvas.intersect(page_rect);
        painter.rect_filled(
            page_rect.translate(vec2(0.0, 3.0)).expand(1.0),
            0.0,
            Color32::from_black_alpha(65),
        );
        let image_painter = painter.with_clip_rect(visible);
        image_painter.rect_filled(page_rect, 0.0, Color32::WHITE);
        image_painter.image(texture.id(), image, crop::FULL, Color32::WHITE);
        let detail_page = if scan {
            workspace
                .scanner
                .overview_page
                .as_ref()
                .filter(|_| workspace.scanner.live_preview.is_none())
        } else {
            workspace.document.page()
        };
        if let Some(page) = detail_page {
            workspace
                .canvas
                .detail
                .paint(&image_painter, page, &texture, image);
        }
        if workspace.canvas.editing {
            crop::paint(&painter, image, selected, workspace.canvas.dragging_crop());
            regions::paint(workspace, &painter, image, scan);
        }
        zoom = Some(scale);
        dimensions = Some(
            ((pixels * selection.max.to_vec2()).round()
                - (pixels * selection.min.to_vec2()).round())
            .max(Vec2::splat(1.0)),
        );
    } else {
        empty(&painter, canvas, dropping);
    }
    footer(workspace, ui, zoom, dimensions);
}

fn current_crop(workspace: &Workspace, scan: bool) -> Rect {
    if let Some(area) = regions::active(workspace, scan) {
        return area;
    }
    let bounds = if scan {
        workspace.scanner.crop
    } else {
        workspace
            .document
            .page()
            .map_or(crop::bounds(crop::FULL), |page| page.crop())
    };
    crop::from_bounds(bounds)
}

fn source_pixels(workspace: &Workspace, scan: bool, texture: &TextureHandle) -> Vec2 {
    let dimensions = if scan {
        workspace.scanner.display_dimensions()
    } else {
        workspace
            .document
            .page()
            .map_or([0; 2], |page| page.uncropped_dimensions())
    };
    if dimensions.contains(&0) {
        texture.resolution_vec2()
    } else {
        vec2(dimensions[0] as f32, dimensions[1] as f32)
    }
}

fn paper_control(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let initial = workspace.paper_format();
    let mut format = initial;
    let paper_label = ui.label("Paper size");
    egui::ComboBox::from_id_salt("paper-format")
        .width(100.0)
        .selected_text(format.label())
        .show_ui(ui, |ui| {
            for preset in PaperFormat::PRESETS {
                ui.selectable_value(&mut format, preset, preset.label());
            }
            if ui
                .selectable_label(matches!(format, PaperFormat::Custom { .. }), "Custom")
                .clicked()
            {
                let [width_mm, height_mm] = format
                    .millimeters()
                    .or(PaperFormat::A4.millimeters())
                    .unwrap_or_default();
                format = PaperFormat::Custom {
                    width_mm,
                    height_mm,
                };
            }
        })
        .response
        .labelled_by(paper_label.id);
    if let PaperFormat::Custom {
        width_mm,
        height_mm,
    } = &mut format
    {
        for (axis, dimension) in [("W", width_mm), ("H", height_mm)] {
            let label = ui.label(axis);
            ui.add(
                egui::DragValue::new(dimension)
                    .speed(CUSTOM_STEP_MM)
                    .range(CUSTOM_STEP_MM..=PaperFormat::MAX_CUSTOM_MM)
                    .suffix(" mm"),
            )
            .labelled_by(label.id);
        }
    }
    if initial != format {
        workspace.set_paper_format(format);
    }
}

fn backdrop(painter: &egui::Painter, rect: Rect, dropping: bool, grid: &mut Option<TextureHandle>) {
    painter.rect(
        rect,
        5.0,
        theme::palette(painter.ctx()).background,
        Stroke::new(
            1.0,
            if dropping {
                theme::palette(painter.ctx()).accent
            } else {
                theme::palette(painter.ctx()).border
            },
        ),
        StrokeKind::Inside,
    );
    let texture = grid.get_or_insert_with(|| {
        let mut tile = egui::ColorImage::filled([GRID_PITCH; 2], Color32::TRANSPARENT);
        tile[(GRID_PITCH / 2, GRID_PITCH / 2)] = Color32::WHITE;
        painter
            .ctx()
            .load_texture("preview-grid", tile, egui::TextureOptions::LINEAR_REPEAT)
    });
    let surface = rect.shrink(2.0);
    let uv = Rect::from_min_size(egui::Pos2::ZERO, surface.size() / GRID_PITCH as f32);
    painter.image(
        texture.id(),
        surface,
        uv,
        theme::palette(painter.ctx()).border,
    );
}

fn empty(painter: &egui::Painter, area: Rect, dropping: bool) {
    let center = area.center();
    let icon = Rect::from_center_size(center - vec2(0.0, 28.0), vec2(46.0, 46.0));
    mark(painter, icon);
    let heading = if dropping {
        "Drop to import"
    } else {
        "No preview yet"
    };
    painter.text(
        center + vec2(0.0, 8.0),
        Align2::CENTER_CENTER,
        heading,
        FontId::proportional(19.0),
        theme::palette(painter.ctx()).text,
    );
    painter.text(
        center + vec2(0.0, 33.0),
        Align2::CENTER_CENTER,
        "Scan a document or drop an image here.",
        FontId::proportional(14.0),
        theme::palette(painter.ctx()).muted,
    );
}

fn footer(
    workspace: &mut Workspace,
    ui: &mut egui::Ui,
    zoom: Option<f32>,
    dimensions: Option<Vec2>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Zoom").color(theme::palette(ui.ctx()).muted));
        ui.add_enabled_ui(zoom.is_some(), |ui| {
            let value = zoom.unwrap_or(1.0);
            if ui
                .add(theme::quiet("−"))
                .on_hover_text("Zoom out")
                .clicked()
            {
                workspace
                    .canvas
                    .zoom_to(value, value / ZOOM_STEP, Vec2::ZERO);
            }
            let percent =
                zoom.map_or_else(|| "100%".into(), |scale| format!("{:.0}%", scale * 100.0));
            if ui
                .add_sized(
                    [55.0, ui.spacing().interact_size.y],
                    egui::Button::new(percent).frame_when_inactive(false),
                )
                .on_hover_text("Actual size (100%)")
                .clicked()
            {
                workspace.canvas.zoom_to(value, 1.0, Vec2::ZERO);
            }
            if ui.add(theme::quiet("+")).on_hover_text("Zoom in").clicked() {
                workspace
                    .canvas
                    .zoom_to(value, value * ZOOM_STEP, Vec2::ZERO);
            }
            if ui
                .add(theme::tool(theme::Icon::Fit, "Fit").selected(workspace.canvas.zoom.is_none()))
                .on_hover_text("Fit to view")
                .clicked()
            {
                workspace.canvas.fit();
            }
        });
        if let Some(size) = dimensions {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::muted(format!("{:.0} × {:.0} px", size.x, size.y)));
                if let Some(error) = workspace.canvas.detail.error() {
                    ui.colored_label(theme::palette(ui.ctx()).error, "Detail unavailable")
                        .on_hover_text(error);
                }
            });
        }
    });
}

pub(super) fn scanner_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    mark(ui.painter(), rect);
}

fn mark(painter: &egui::Painter, rect: Rect) {
    let point = |x, y| rect.lerp_inside(vec2(x, y));
    let stroke = Stroke::new(1.5, theme::palette(painter.ctx()).accent);
    painter.rect_filled(rect, 6.0, theme::palette(painter.ctx()).surface);
    painter.rect_stroke(
        Rect::from_min_max(point(0.30, 0.16), point(0.70, 0.58)),
        1.0,
        stroke,
        StrokeKind::Inside,
    );
    painter.hline(
        point(0.37, 0.29).x..=point(0.62, 0.29).x,
        point(0.37, 0.29).y,
        stroke,
    );
    let body = Rect::from_min_max(point(0.16, 0.51), point(0.84, 0.81));
    painter.rect(
        body,
        2.0,
        theme::palette(painter.ctx()).surface,
        stroke,
        StrokeKind::Inside,
    );
    painter.line_segment([point(0.30, 0.65), point(0.62, 0.65)], stroke);
}
