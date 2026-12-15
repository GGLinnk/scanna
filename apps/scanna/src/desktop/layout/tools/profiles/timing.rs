//! Edit session limits together, keeping invalid drafts away from the scanner.

use crate::desktop::{theme, workspace::TimeoutFields};
use eframe::egui;
use scanna::AirScanTimeouts;

pub(super) fn show(
    ui: &mut egui::Ui,
    fields: &mut TimeoutFields,
    active: AirScanTimeouts,
    focus: bool,
) -> Option<AirScanTimeouts> {
    ui.horizontal(|ui| {
        ui.label(theme::emphasis("AirScan timeouts"));
        super::hint(ui, egui::Key::W);
    });
    let (confirm, _) = super::pair::edit(
        ui,
        [
            (
                "Response (s)",
                &mut fields.headers,
                "Wait for the scanner to start sending data (Alt+W)",
            ),
            (
                "Full page (s)",
                &mut fields.page,
                "Receive the entire page, including the initial wait and retries",
            ),
        ],
        focus,
    );
    let Some(limits) = fields.limits() else {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                theme::palette(ui.ctx()).error,
                "Use positive whole seconds. Limits unchanged.",
            );
            if ui.link("Revert").clicked() {
                *fields = active.into();
            }
        });
        return None;
    };
    let changed = limits != active;
    let commit = changed && confirm;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(if changed && !commit {
            "Press Enter or leave the field to apply for this session."
        } else {
            "This session only. Full page time includes retries."
        }));
    });
    commit.then_some(limits)
}
