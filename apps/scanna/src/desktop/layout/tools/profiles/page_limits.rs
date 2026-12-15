//! Keep source bytes and decoded pixel area distinct from the totals for the scan.

use super::pair;
use crate::desktop::{
    theme,
    workspace::{InvalidPageField, PageFields},
};
use eframe::egui;
use scanna::PageLimits;

pub(super) fn settings(ui: &mut egui::Ui, draft: &mut Option<PageFields>, focus: bool) {
    theme::separate_sections(ui);
    let active = PageLimits::current();
    let fields = draft.get_or_insert_with(|| active.into());
    if let Some(limits) = show(ui, fields, active, focus) {
        limits.apply();
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    fields: &mut PageFields,
    active: PageLimits,
    focus: bool,
) -> Option<PageLimits> {
    ui.horizontal(|ui| {
        ui.label(theme::emphasis("Page limits"));
    });
    let (confirm, [input, pixels]) = pair::edit(
        ui,
        [
            (
                "Input bytes",
                &mut fields.bytes,
                "Bytes in a file or scanner stream, including row padding",
            ),
            (
                "Pixels",
                &mut fields.pixels,
                "Width times height of one side before local cropping",
            ),
        ],
        egui::Key::U,
        focus,
    );
    let limits = match fields.limits() {
        Ok(limits) => limits,
        Err(error) => {
            let (field, message) = match error {
                InvalidPageField::Bytes(e) => (&input, pair::guidance(e, "Input bytes", u64::MAX)),
                InvalidPageField::Pixels(e) => (&pixels, pair::guidance(e, "Pixels", u64::MAX)),
            };
            if super::pair::restore(ui, &message, "Restore page limits") {
                *fields = active.into();
                field.request_focus();
            }
            return None;
        }
    };
    let changed = limits != active;
    // Reserve the recovery row before any error appears at the bottom of the scroll area.
    theme::feedback(
        ui,
        if changed && !confirm {
            "Press Enter or leave the field to apply for this session."
        } else {
            "Bytes apply per stream. Pixels count per decoded side."
        },
        None,
    );
    (changed && confirm).then_some(limits)
}
