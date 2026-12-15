//! Received sides and the open document have different numbering and lifetimes.

use super::{Workspace, navigation, theme};
use crate::desktop::worker::VISIBLE_SIDES;
use eframe::egui;
use scanna::PageNumber;

pub(super) fn strip(workspace: &mut Workspace, ui: &mut egui::Ui) {
    ui.label(theme::emphasis("Side"));
    navigation::draw(workspace, ui, false);
    let Some(worker) = &mut workspace.worker else {
        return;
    };
    // Reserve all four slots before the first side arrives. Never let a tile
    // intrude on the action that returns to the scanner.
    let live_label = "Live preview";
    let count = VISIBLE_SIDES as f32;
    let available =
        ui.available_width() - theme::button_width(ui, live_label) - theme::SECTION_SPACE;
    let width = (available / count - ui.spacing().item_spacing.x)
        .floor()
        .min(theme::CONTROL_HEIGHT * 2. + theme::SECTION_SPACE);
    let mut clicked = None;
    for (&index, texture) in &worker.recent {
        let Some(number) = PageNumber::from_index(index) else {
            continue;
        };
        let selected = worker.review.selection() == Some(number);
        let edge = theme::FIELD_HEIGHT - theme::ITEM_SPACE;
        let image = egui::Image::new(texture).max_width(edge).max_height(edge);
        let label = index + 1;
        let title = format!("Inspect side {label}");
        let open = ui.push_id(("physical-side", index), |ui| {
            let number = label.to_string();
            let text = theme::button_width(ui, &number) - ui.spacing().item_spacing.x;
            let tile = if width >= text + edge + ui.spacing().icon_spacing {
                egui::Button::new((image, number))
            } else if width >= text {
                egui::Button::new(number)
            } else {
                egui::Button::new(image)
            };
            ui.add_sized(
                [width, theme::CONTROL_HEIGHT],
                tile.frame_when_inactive(selected).selected(selected),
            )
            .accessible_name(&title)
            .on_hover_text(title)
            .clicked()
        });
        if open.inner {
            clicked = Some(number);
        }
    }
    if let Some(side) = clicked {
        worker.inspect(Some(side), ui.ctx());
    }
    let live = worker.review.selection().is_none()
        && (workspace.show_scan_preview || workspace.document.page().is_none());
    let return_to_scanner = ui
        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme::tab(ui, live, live_label).clicked()
        })
        .inner;
    if return_to_scanner {
        worker.inspect(None, ui.ctx());
        workspace.show_scanner_preview(true);
    }
}
