use eframe::egui::{self, RichText};

use crate::desktop::{Workspace, theme};

const TILE_WIDTH: f32 = 156.0;
const TILE_HEIGHT: f32 = 46.0;
const THUMBNAIL_EDGE: f32 = 32.0;
const TOOLS_MIN_WIDTH: f32 = 620.0;

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let count = workspace.document.pages().len();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Pages").strong());
        ui.label(theme::muted(count.to_string()));
        if let Some(index) = workspace.document.selection() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(active, |ui| {
                    if ui.available_width() < TOOLS_MIN_WIDTH {
                        ui.menu_button("Page actions", |ui| {
                            page_actions(workspace, ui, index, count, true);
                        });
                    } else {
                        page_actions(workspace, ui, index, count, false);
                    }
                });
            });
        }
    });
    let count = workspace.document.pages().len();
    if count == 0 {
        return;
    }

    let selected = workspace.document.selection();
    let mut clicked = None;
    egui::ScrollArea::horizontal()
        .id_salt("document-pages")
        .auto_shrink([false, true])
        .show_viewport(ui, |ui, viewport| {
            let stride = TILE_WIDTH + ui.spacing().item_spacing.x;
            let first = ((viewport.min.x / stride).floor() as usize).min(count);
            let end = ((viewport.max.x / stride).ceil() as usize).min(count);
            ui.set_min_width(count as f32 * stride - ui.spacing().item_spacing.x);
            ui.horizontal(|ui| {
                ui.add_space(first as f32 * stride);
                for index in first..end {
                    let page = &workspace.document.pages()[index];
                    let texture = workspace
                        .thumbnails
                        .entry(page.snapshot_path().to_path_buf())
                        .or_insert_with(|| {
                            theme::texture(ui.ctx(), "page-thumbnail", &page.thumbnail())
                        });
                    let image = egui::Image::new(&*texture)
                        .max_width(THUMBNAIL_EDGE)
                        .max_height(THUMBNAIL_EDGE);
                    let label = format!("{}   {}", index + 1, page.name());
                    let tile = egui::Button::image_and_text(image, label)
                        .selected(selected == Some(index))
                        .truncate();
                    let tile = ui
                        .add_enabled_ui(active, |ui| ui.add_sized([TILE_WIDTH, TILE_HEIGHT], tile))
                        .inner;
                    let [width, height] = page.dimensions();
                    if tile
                        .on_hover_text(format!("{}\n{width} × {height} px", page.name()))
                        .clicked()
                    {
                        clicked = Some(index);
                    }
                }
            });
        });
    if let Some(index) = clicked {
        workspace.select(index, ui.ctx());
    }
}

fn page_actions(
    workspace: &mut Workspace,
    ui: &mut egui::Ui,
    index: usize,
    count: usize,
    menu: bool,
) {
    let mut acted = true;
    if ui
        .button("Remove")
        .on_hover_text("Remove selected page")
        .clicked()
    {
        workspace.remove(ui.ctx());
    } else if ui
        .add_enabled(index + 1 < count, egui::Button::new("Move later"))
        .clicked()
    {
        workspace.move_page(1);
    } else if ui
        .add_enabled(index > 0, egui::Button::new("Move earlier"))
        .clicked()
    {
        workspace.move_page(-1);
    } else if ui.button("Rotate right").clicked() {
        workspace.rotate(true, ui.ctx());
    } else if ui.button("Rotate left").clicked() {
        workspace.rotate(false, ui.ctx());
    } else {
        acted = false;
    }
    if menu && acted {
        ui.close();
    }
}
