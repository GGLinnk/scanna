//! Set the limits of one physical acquisition independently of filing and driver settings.

use crate::desktop::{
    theme,
    workspace::{InvalidScanField, ScanFields},
};
use eframe::egui;
use scanna::ScanLimits;

pub(super) fn settings(ui: &mut egui::Ui, draft: &mut Option<ScanFields>, focus: bool) {
    theme::separate_sections(ui);
    let active = ScanLimits::current();
    let fields = draft.get_or_insert_with(|| active.into());
    if let Some(limits) = show(ui, fields, active, focus) {
        limits.apply();
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    fields: &mut ScanFields,
    active: ScanLimits,
    focus: bool,
) -> Option<ScanLimits> {
    ui.horizontal(|ui| {
        ui.label(theme::emphasis("Scan limits"));
        super::hint(ui, egui::Key::S);
    });
    let (confirm, [sides, total]) = super::pair::edit(
        ui,
        [
            (
                "Sides",
                &mut fields.sides,
                "Maximum sides per scan, including blank backs (Alt+S)",
            ),
            (
                "Total (MiB)",
                &mut fields.mebibytes,
                "Decoded image size before cleanup and cropping",
            ),
        ],
        focus,
    );
    let limits = match fields.limits() {
        Ok(limits) => limits,
        Err(error) => {
            let (field, message) = match error {
                InvalidScanField::Sides(e) => (&sides, guidance(e, "Sides")),
                InvalidScanField::Mebibytes(e) => (&total, guidance(e, "Total (MiB)")),
            };
            ui.horizontal(|ui| {
                ui.colored_label(theme::palette(ui.ctx()).error, message);
                if ui.link("Restore limits").clicked() {
                    *fields = active.into();
                    field.request_focus();
                }
            });
            return None;
        }
    };
    let changed = limits != active;
    ui.horizontal(|ui| {
        ui.label(theme::muted(if changed && !confirm {
            "Press Enter or leave the field to apply for this session."
        } else {
            "Per scan, including blank sides. Size uses decoded pixels."
        }));
    });
    (changed && confirm).then_some(limits)
}

fn guidance(error: std::num::ParseIntError, field: &str) -> String {
    use std::num::IntErrorKind;
    match error.kind() {
        IntErrorKind::PosOverflow => format!("{field} cannot exceed {}.", u32::MAX),
        IntErrorKind::Empty => format!("Enter a value for {field}."),
        IntErrorKind::Zero => format!("{field} must be greater than zero."),
        _ => format!("Use a whole number for {field}."),
    }
}
