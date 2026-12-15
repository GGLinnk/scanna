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
    });
    let (confirm, [sides, total]) = super::pair::edit(
        ui,
        [
            (
                "Sides",
                &mut fields.sides,
                "Maximum sides per scan, including blank backs",
            ),
            (
                "Total (MiB)",
                &mut fields.mebibytes,
                "Decoded image size before cleanup and cropping",
            ),
        ],
        egui::Key::S,
        focus,
    );
    let limits = match fields.limits() {
        Ok(limits) => limits,
        Err(error) => {
            let (field, message) = match error {
                InvalidScanField::Sides(e) => (&sides, super::pair::guidance(e, "Sides", u32::MAX)),
                InvalidScanField::Mebibytes(e) => {
                    (&total, super::pair::guidance(e, "Total (MiB)", u32::MAX))
                }
            };
            if super::pair::restore(ui, &message, "Restore limits") {
                *fields = active.into();
                field.request_focus();
            }
            return None;
        }
    };
    let changed = limits != active;
    theme::feedback(
        ui,
        if changed && !confirm {
            "Press Enter or leave the field to apply for this session."
        } else {
            "Per scan, including blank sides. Size uses decoded pixels."
        },
        None,
    );
    (changed && confirm).then_some(limits)
}
