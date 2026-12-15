mod crop;
mod detail;
mod incoming;
mod orientation;
pub(super) mod regions;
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
    let tall = ui.ctx().viewport_rect().height() >= super::ROOMY_HEIGHT;
    if tall {
        ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE + theme::ACTION_PADDING;
    }
    if let Some(worker) = &mut workspace.worker
        && worker.review.selection().is_some()
    {
        incoming::draw(worker, ui);
        return;
    }
    ui.horizontal(|ui| {
        ui.heading("Preview");
        if let Some(index) = workspace.document.selection() {
            // Keep the tab IDs stable when the scanner bed hides the page controls.
            ui.push_id("page-orientation", |ui| {
                if !workspace.show_scan_preview {
                    orientation::show(workspace, ui, active);
                }
            });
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
            || workspace.scanner.transfer.is_none() && workspace.scanner.series_pages().is_none());
    let texture = if scan {
        workspace.scanner.preview_texture()
    } else {
        workspace.preview.as_ref()
    }
    .cloned();
    ui.horizontal_wrapped(|ui| {
        if ui.available_width() > super::MIN_PREVIEW_WIDTH {
            ui.spacing_mut().item_spacing.x = theme::SECTION_SPACE + theme::ACTION_PADDING;
        }
        let compact = ui.available_width() <= super::MIN_PREVIEW_WIDTH
            && !scan
            && regions::active(workspace, false).is_some();
        ui.add_enabled_ui(editable, |ui| paper_control(workspace, ui, compact));
        if texture.is_none() {
            return;
        }
        theme::separate_tools(ui);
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
    let reserved = if texture.is_some() {
        FOOTER_HEIGHT + ui.spacing().item_spacing.y
    } else {
        0.
    };
    let height = (ui.available_height() - reserved).max(1.);
    let (canvas, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(canvas);
    let dropping = active && ui.input(|input| !input.raw.hovered_files.is_empty());
    backdrop(&painter, canvas, dropping, &mut workspace.canvas.grid);
    if let Some(texture) = texture {
        let pixels = source_pixels(workspace, scan, &texture);
        let original = selection;
        let (image, scale) = workspace
            .canvas
            .interact(&response, pixels, &mut selection, editable);
        if !workspace.canvas.dragging_crop() && !response.drag_stopped() {
            workspace.edits.cropping = false;
        }
        if editable
            && workspace.canvas.editing
            && response.clicked()
            && let Some(position) = response.interact_pointer_pos()
        {
            regions::pick(workspace, scan, image, position);
            selection = current_crop(workspace, scan);
        } else if selection != original {
            workspace.set_crop(crop::bounds(selection));
            selection = current_crop(workspace, scan);
        }
        let selected = crop::project(image, selection);
        let page_rect = if workspace.canvas.editing {
            image
        } else {
            selected
        };
        let image_painter = image_layer(&painter, canvas, page_rect, image, &texture);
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
            crop::paint(
                &painter,
                image,
                selected,
                regions::areas(workspace, scan).0,
                workspace.canvas.dragging_crop(),
            );
            regions::paint(workspace, &painter, image, scan);
        }
        let dimensions = ((pixels * selection.max.to_vec2()).round()
            - (pixels * selection.min.to_vec2()).round())
        .max(Vec2::splat(1.0));
        footer(workspace, ui, scale, dimensions, pixels, editable, scan);
    } else {
        let scanning = workspace.scanner.transfer.is_some();
        let available = active && !scanning;
        let over = available && response.hovered();
        empty(&painter, canvas, dropping, scanning, over);
        if available {
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "Import images")
            });
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                workspace.open_files(super::FileMode::Import, ui.ctx());
            }
        }
    }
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

fn paper_control(workspace: &mut Workspace, ui: &mut egui::Ui, compact: bool) {
    let initial = workspace.paper_format();
    let mut format = initial;
    let paper_label = ui
        .label(if compact { "Paper" } else { "Paper size" })
        .on_hover_text("Output paper size");
    egui::ComboBox::from_id_salt("paper-format")
        .width(100.0)
        .selected_text(format.label())
        .show_ui(ui, |ui| {
            theme::menu_list(ui);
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

fn empty(painter: &egui::Painter, area: Rect, dropping: bool, scanning: bool, over: bool) {
    let center = area.center();
    let palette = theme::palette(painter.ctx());
    let accent = palette.accent;
    let sheet = Rect::from_center_size(center - vec2(0., 33.), vec2(52., 66.));
    let frame = sheet.expand2(vec2(16., 5.));
    let edge = Stroke::new(
        1.4,
        if over || dropping {
            accent
        } else {
            palette.muted
        },
    );
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            let corner = frame.center() + frame.size() * vec2(x, y) * 0.5;
            painter.line_segment([corner, corner - vec2(10. * x, 0.)], edge);
            painter.line_segment([corner, corner - vec2(0., 10. * y)], edge);
        }
    }
    painter.rect(
        sheet.translate(vec2(4., 4.)),
        4.,
        palette.surface,
        Stroke::new(1., palette.border),
        StrokeKind::Inside,
    );
    painter.rect(
        sheet,
        4.,
        palette.panel,
        Stroke::new(1., palette.muted),
        StrokeKind::Inside,
    );
    let at = sheet.left_top() + vec2(9., 12.);
    for (row, len) in [18., 34., 30., 34., 23.].into_iter().enumerate() {
        let y = at.y + row as f32 * 10.;
        let line = if row == 0 {
            Stroke::new(3., accent)
        } else {
            Stroke::new(1.5, palette.muted)
        };
        painter.hline(at.x..=at.x + len, y, line);
    }
    let y = sheet.center().y + 3.;
    painter.hline(
        frame.x_range(),
        y,
        Stroke::new(7., accent.gamma_multiply(0.14)),
    );
    painter.hline(frame.x_range(), y, Stroke::new(1.5, accent));
    let (heading, hint) = if dropping {
        (
            "Drop images to import",
            "Pages will be added to this document.",
        )
    } else if scanning {
        (
            "Scanning",
            "The preview will appear as the scanner sends image data.",
        )
    } else {
        ("Scan a document", "Drop images here or click to browse")
    };
    painter.text(
        center + vec2(0., 34.),
        Align2::CENTER_CENTER,
        heading,
        FontId::proportional(21.),
        palette.text,
    );
    painter.text(
        center + vec2(0., 61.),
        Align2::CENTER_CENTER,
        hint,
        FontId::proportional(14.),
        if over || dropping {
            accent
        } else {
            palette.muted
        },
    );
}

const SHADOW_OFFSET: f32 = 3.;
const SHADOW_ALPHA: u8 = 65;
const PERCENT: f32 = 100.;
const ZOOM_LABEL_WIDTH: f32 = 55.;

fn image_layer(
    painter: &egui::Painter,
    canvas: Rect,
    page_rect: Rect,
    image: Rect,
    texture: &TextureHandle,
) -> egui::Painter {
    let visible = canvas.intersect(page_rect);
    painter.rect_filled(
        page_rect.translate(vec2(0., SHADOW_OFFSET)).expand(1.0),
        0.0,
        Color32::from_black_alpha(SHADOW_ALPHA),
    );
    let image_painter = painter.with_clip_rect(visible);
    image_painter.rect_filled(page_rect, 0.0, Color32::WHITE);
    image_painter.image(texture.id(), image, crop::FULL, Color32::WHITE);

    image_painter
}

fn zoom_controls(ui: &mut egui::Ui, canvas: &mut CanvasView, value: f32) {
    ui.label(RichText::new("Zoom").color(theme::palette(ui.ctx()).muted));
    ui.scope(|ui| {
        if ui
            .add(theme::quiet("−"))
            .on_hover_text("Zoom out")
            .clicked()
        {
            canvas.zoom_to(value, value / ZOOM_STEP, Vec2::ZERO);
        }
        let percent = format!("{:.0}%", value * PERCENT);
        if ui
            .add_sized(
                [ZOOM_LABEL_WIDTH, ui.spacing().interact_size.y],
                egui::Button::new(percent).frame_when_inactive(false),
            )
            .on_hover_text("Actual size (100%)")
            .clicked()
        {
            canvas.zoom_to(value, 1.0, Vec2::ZERO);
        }
        if ui.add(theme::quiet("+")).on_hover_text("Zoom in").clicked() {
            canvas.zoom_to(value, value * ZOOM_STEP, Vec2::ZERO);
        }
        if ui
            .add(theme::tool(theme::Icon::Fit, "Fit").selected(canvas.zoom.is_none()))
            .on_hover_text("Fit to view")
            .clicked()
        {
            canvas.fit();
        }
    });
}

fn footer(
    workspace: &mut Workspace,
    ui: &mut egui::Ui,
    value: f32,
    size: Vec2,
    pixels: Vec2,
    editable: bool,
    scan: bool,
) {
    ui.horizontal(|ui| {
        zoom_controls(ui, &mut workspace.canvas, value);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let dpi = if scan {
                workspace
                    .scanner
                    .overview_page
                    .as_ref()
                    .and_then(|p| p.dpi())
                    .or(workspace.scanner.preview_dpi.map(|dpi| [dpi; 2]))
            } else {
                workspace.document.page().and_then(|p| p.dpi())
            };
            let pixels_label = format!("{:.0} × {:.0} px", size.x, size.y);
            ui.add_enabled_ui(editable, |ui| {
                ui.menu_button(pixels_label, |ui| {
                    let mut bounds = current_crop(workspace, scan);
                    if regions::coordinates(ui, &mut bounds, pixels, dpi) {
                        workspace.set_crop(crop::bounds(bounds));
                    }
                })
                .response
                .on_hover_text("Edit the crop by exact coordinates");
            });
            if let Some([x, y]) = dpi
                && ui.available_width() >= 182.
            {
                ui.label(theme::muted(format!(
                    "{:.1} × {:.1} mm",
                    size.x * 25.4 / x,
                    size.y * 25.4 / y
                )));
            }
            theme::info(ui, workspace.canvas.detail.error());
        });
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
