//! Display only the current output view, including its source page and numbered area.

use super::defaults::*;
use crate::desktop::{Workspace, theme};
use eframe::egui::{self, Align, Color32, Key, Layout, Modifiers, Rect, Sense, pos2, vec2};

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let choice = workspace.printer.scope.resolve(workspace).ok();
    let preview = choice.as_ref().and_then(|selection| {
        scanna::PrintPreview::select(workspace.document.pages(), selection).ok()
    });
    let pages = preview.as_ref().map_or(&[][..], |preview| preview.views());
    let viewer = &mut workspace.printer.viewer;
    viewer.select(choice.filter(|_| !pages.is_empty()), pages.len());
    navigation(ui, &mut viewer.index, pages.len());

    let height = (ui.available_height() - theme::FIELD_HEIGHT - theme::ITEM_SPACE).max(1.);
    let (canvas, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let colors = theme::palette(ui.ctx());
    ui.painter().rect_filled(canvas, CORNER, colors.background);
    let Some(entry) = pages.get(viewer.index) else {
        message(ui, canvas, "No pages to preview", colors.muted);
        return;
    };

    let number = entry.source.index() + 1;
    let label = match entry.area {
        Some(area) => format!("Page {number}  ·  Area {}", area.0 + 1),
        None => format!("Page {number}"),
    };
    let name = workspace.document.pages()[entry.source.index()].name();
    let [width, height] = entry.page.dimensions();
    let description = format!("{label}  ·  {name}  ·  {width} × {height} px");
    let status = format!(
        "Preview {} of {}. {description}",
        viewer.index + 1,
        pages.len()
    );
    let enlarged = viewer.preview_only;
    let offset = viewer.offset;
    match viewer.image(entry.page, ui.ctx()) {
        Some(Ok(texture)) => {
            let pixels = vec2(width as f32, height as f32);
            let mut view = ui.new_child(egui::UiBuilder::new().max_rect(canvas));
            view.shrink_clip_rect(canvas);
            let mut scroll = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt(("print-zoom", texture.id(), enlarged));
            if enlarged {
                for (key, direction) in [(Key::PageDown, 1.), (Key::PageUp, -1.)] {
                    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                        scroll = scroll.vertical_scroll_offset(
                            offset + direction * canvas.height() * (1. - PAGE_OVERLAP),
                        );
                    }
                }
            }
            let result = scroll.show(&mut view, |ui| {
                let frame = canvas.shrink(IMAGE_MARGIN);
                let scale = page_scale(frame.size(), pixels, enlarged);
                let extent = (pixels * scale).max(vec2(1., 1.));
                let size = vec2(
                    canvas.width(),
                    canvas.height().max(extent.y + 2. * IMAGE_MARGIN),
                );
                let (bounds, _) = ui.allocate_exact_size(size, Sense::hover());
                let page = Rect::from_center_size(bounds.center(), extent);
                ui.painter().rect_filled(page, 0., Color32::WHITE);
                ui.painter().image(
                    texture.id(),
                    page,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
            });
            viewer.offset = result.state.clamped_offset().y;
            response.on_hover_text(&description);
        }
        Some(Err(error)) => {
            let rect =
                Rect::from_center_size(canvas.center(), egui::Vec2::splat(theme::FIELD_HEIGHT));
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                theme::info(ui, Some(&format!("Preview unavailable. {error}")));
            });
        }
        None => {
            ui.place(
                Rect::from_center_size(canvas.center(), vec2(SPINNER, SPINNER)),
                egui::Spinner::new(),
            );
        }
    }

    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), theme::FIELD_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            let details = ui.label(theme::emphasis(label));
            ui.ctx().accesskit_node_builder(details.id, |node| {
                node.set_role(egui::accesskit::Role::Status);
                node.set_live(egui::accesskit::Live::Polite);
                node.set_live_atomic();
                node.clear_value();
                node.set_label(status);
            });
            ui.add(egui::Label::new(theme::muted(name)).truncate())
                .on_hover_text(name);
        },
    );
}

fn page_scale(frame: egui::Vec2, pixels: egui::Vec2, enlarged: bool) -> f32 {
    let width = frame.x / pixels.x;
    let fit = width.min(frame.y / pixels.y);
    if enlarged {
        width.min(fit * ZOOM_LIMIT)
    } else {
        fit
    }
}

fn message(ui: &egui::Ui, rect: Rect, text: &str, color: Color32) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        color,
    );
}

fn navigation(ui: &mut egui::Ui, position: &mut usize, count: usize) {
    let mut previous = false;
    let mut next = false;
    if !crate::desktop::layout::popup_open(ui.ctx()) {
        ui.input_mut(|input| {
            previous = input.consume_key(Modifiers::ALT, Key::ArrowLeft);
            next = input.consume_key(Modifiers::ALT, Key::ArrowRight);
        });
    }
    let last = count.saturating_sub(1);
    if previous {
        *position = position.saturating_sub(1);
    }
    if next {
        *position = (*position + 1).min(last);
    }
    ui.horizontal(|ui| {
        if ui.available_width() >= PREVIEW_WIDTH {
            ui.label(theme::emphasis("Preview").heading());
        } else {
            ui.label(theme::emphasis("Preview"));
        }
        if count == 0 {
            return;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if arrow(ui, "→", "Next output page", *position < last) {
                *position += 1;
            }
            let width = theme::label_width(ui, &format!("{count} of {count}"));
            let (number, _) =
                ui.allocate_exact_size(vec2(width, theme::FIELD_HEIGHT), Sense::hover());
            if arrow(ui, "←", "Previous output page", *position > 0) {
                *position -= 1;
            }
            ui.place(
                number,
                egui::Label::new(format!("{} of {count}", *position + 1)),
            );
        });
    });
}

fn arrow(ui: &mut egui::Ui, glyph: &str, action: &str, enabled: bool) -> bool {
    let button = theme::quiet(glyph).min_size(vec2(theme::FIELD_HEIGHT, theme::FIELD_HEIGHT));
    let response = ui.add_enabled(enabled, button).on_hover_text(action);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(action));
    response.clicked()
}
