use super::{TITLE_HEIGHT, menu::window, preview::scanner_mark};
use crate::desktop::theme;
use eframe::egui::{self, Key, Modifiers, ViewportBuilder, ViewportId};

pub(in crate::desktop) fn focus(ctx: &egui::Context, title: &str) {
    ctx.send_viewport_cmd_to(
        ViewportId::from_hash_of(title),
        egui::ViewportCommand::Focus,
    );
}

/// Draws a native tool window that shares the document and never takes exclusive input.
pub(super) fn auxiliary(
    parent: &egui::Ui,
    title: &'static str,
    size: [f32; 2],
    mut content: impl FnMut(&mut egui::Ui),
) -> bool {
    let builder = ViewportBuilder::default()
        .with_title(format!("{title} · Scanna"))
        .with_decorations(false)
        .with_inner_size(size)
        .with_min_inner_size([size[0].min(500.), size[1].min(310.)]);
    parent
        .ctx()
        .show_viewport_immediate(ViewportId::from_hash_of(title), builder, |ui, _| {
            let mut close = ui.input(|i| i.viewport().close_requested());
            if !ui.ctx().any_popup_open() {
                close |= ui.input_mut(|i| {
                    i.consume_key(Modifiers::NONE, Key::Escape)
                        || i.consume_key(Modifiers::COMMAND, Key::W)
                });
            }
            egui::Panel::top(("tool-bar", title))
                .exact_size(TITLE_HEIGHT)
                .frame(egui::Frame::new().fill(theme::TITLE))
                .show(ui, |ui| {
                    ui.set_height(TITLE_HEIGHT);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.;
                        ui.add_space(10.);
                        scanner_mark(ui, 22.);
                        ui.add_space(6.);
                        ui.strong(title);
                        close |= window::controls(ui, None);
                    });
                    window::resize(ui);
                });
            egui::CentralPanel::default()
                .frame(theme::panel())
                .show(ui, |ui| {
                    if !close {
                        content(ui);
                    }
                });
            close
        })
}
