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
        ui.label(theme::heading(ui, "AirScan wait times", egui::Key::W));
    });
    let (confirm, _) = super::pair::edit(
        ui,
        [
            (
                "Response (s)",
                &mut fields.headers,
                "Wait for the scanner to start sending data",
            ),
            (
                "Full page (s)",
                &mut fields.page,
                "Receive the entire page, including the initial wait and retries",
            ),
        ],
        egui::Key::W,
        focus,
    );
    let Some(limits) = fields.limits() else {
        if super::pair::restore(
            ui,
            "Use positive whole seconds. Limits unchanged.",
            "Revert",
        ) {
            *fields = active.into();
        }
        return None;
    };
    let changed = limits != active;
    let commit = changed && confirm;
    theme::feedback(
        ui,
        if changed && !commit {
            "Press Enter or leave the field to apply for this session."
        } else {
            "This session only. Full page time includes retries."
        },
        None,
    );
    commit.then_some(limits)
}
