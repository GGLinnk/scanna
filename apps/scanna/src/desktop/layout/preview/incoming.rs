//! Show an unedited side without borrowing the live canvas or the document's crop state.

use super::{FOOTER_HEIGHT, backdrop, crop, image_layer, theme, zoom_controls};
use crate::desktop::worker::Worker;
use eframe::egui;
use scanna::SheetSide;

pub(super) fn draw(worker: &mut Worker, ui: &mut egui::Ui) {
    let (Some(side), Some(texture)) = (worker.review.selection(), worker.side_texture.as_ref())
    else {
        return;
    };
    let page = &worker.review.sides()[side.index()];
    let [width, height] = page.dimensions();
    let number = side.index() + 1;
    let face = match page.sheet_side() {
        Some(SheetSide::Front) => " · Front",
        Some(SheetSide::Back) => " · Back",
        None => "",
    };
    ui.horizontal(|ui| {
        ui.set_height(theme::FIELD_HEIGHT);
        ui.heading("Preview");
        ui.add_space(theme::SECTION_SPACE);
        ui.label(theme::emphasis(format!("Side {number}{face}")));
    });
    ui.horizontal(|ui| {
        ui.set_height(theme::FIELD_HEIGHT);
        ui.label(theme::muted("Original scan"));
        ui.add_space(theme::SECTION_SPACE);
        let bits = page.bits_per_channel();
        ui.label(theme::muted(format!(
            "{width} × {height} px  ·  {bits} bits per channel"
        )));
    });
    let reserved = FOOTER_HEIGHT + ui.spacing().item_spacing.y;
    let extent = egui::vec2(
        ui.available_width(),
        (ui.available_height() - reserved).max(1.),
    );
    let (canvas, response) = ui.allocate_exact_size(extent, egui::Sense::click_and_drag());
    let painter = ui.painter_at(canvas);
    let view = &mut worker.side_canvas;
    view.editing = false;
    backdrop(&painter, canvas, false, &mut view.grid);
    let pixels = egui::vec2(width as f32, height as f32);
    let mut bounds = crop::FULL;
    let (image, scale) = view.interact(&response, pixels, &mut bounds, false);
    let layer = image_layer(&painter, canvas, image, image, texture);
    view.detail.paint(&layer, page, texture, image);
    ui.horizontal(|ui| {
        zoom_controls(ui, view, scale);
        theme::info(ui, view.detail.error());
    });
}
