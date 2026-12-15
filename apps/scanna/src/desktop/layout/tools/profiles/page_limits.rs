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
        super::hint(ui, egui::Key::U);
    });
    let (confirm, [input, pixels]) = pair::edit(
        ui,
        [
            (
                "Input bytes",
                &mut fields.bytes,
                "Bytes in a file or scanner stream, including row padding (Alt+U)",
            ),
            (
                "Pixels",
                &mut fields.pixels,
                "Width times height of one side before local cropping",
            ),
        ],
        focus,
    );
    let limits = match fields.limits() {
        Ok(limits) => limits,
        Err(error) => {
            let (field, message) = match error {
                InvalidPageField::Bytes(e) => (&input, pair::guidance(e, "Input bytes", u64::MAX)),
                InvalidPageField::Pixels(e) => (&pixels, pair::guidance(e, "Pixels", u64::MAX)),
            };
            ui.horizontal_wrapped(|ui| {
                // Wrap the entire action, keeping the error and link in separate text runs.
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let notice = ui.colored_label(theme::palette(ui.ctx()).error, message);
                let restore = ui.link("Restore page limits");
                if field.changed() && restore.rect.top() > notice.rect.bottom() {
                    restore.scroll_to_me(Some(egui::Align::Max));
                }
                if restore.clicked() {
                    *fields = active.into();
                    field.request_focus();
                }
            });
            return None;
        }
    };
    let changed = limits != active;
    // Reserve the recovery row before any error appears at the bottom of the scroll area.
    ui.horizontal(|ui| {
        ui.label(theme::muted(if changed && !confirm {
            "Press Enter or leave the field to apply for this session."
        } else {
            "Bytes apply per stream. Pixels count per decoded side."
        }));
    });
    (changed && confirm).then_some(limits)
}
