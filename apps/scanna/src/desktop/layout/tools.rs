mod color;
mod naming;
mod profiles;
mod reading;
use crate::desktop::{Workspace, theme};
use eframe::egui;
use scanna::{Cleanup, Tone};

pub(super) fn adjustments(w: &mut Workspace, ui: &mut egui::Ui) {
    let active = w.worker.is_none() && w.scanner.series_pages().is_none();
    ui.add_enabled_ui(active, |ui| {
        ui.set_max_width(ui.available_width() - theme::SECTION_SPACE);
        let cleanup = &mut w.scanner.options.cleanup;
        ui.horizontal(|ui| {
            ui.label(theme::emphasis("Color treatment"));
            if let Some(page) = w.document.page() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(theme::muted(format!("{}-bit page", page.bits_per_channel())))
                        .on_hover_text("Bits per channel stored in the current page before applying these settings.");
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (tone, label) in [
                (Tone::Color, "Color"),
                (Tone::Gray, "Gray"),
                (Tone::Document, "Paper"),
                (Tone::Negative, "Negative"),
                (Tone::Sepia, "Sepia"),
                (Tone::Blue, "Blue"),
            ] {
                ui.selectable_value(&mut cleanup.tone, tone, label);
            }
        });
        if cleanup.tone == Tone::Document {
            ui.label(theme::muted("Paper converts the result to black and white."));
        }
        theme::separate_sections(ui);
        color::slider(ui, "Brightness", &mut cleanup.brightness, Cleanup::MAX_BRIGHTNESS, "");
        theme::separate_sections(ui);
        color::slider(ui, "Contrast", &mut cleanup.contrast, Cleanup::MAX_CONTRAST, "%");
        theme::separate_sections(ui);
        ui.label(theme::emphasis("Page cleanup"));
        for (setting, label) in [
            (&mut cleanup.white_balance, "White balance"),
            (&mut cleanup.auto_orient, "Orient printed pages"),
            (&mut cleanup.deskew, "Straighten text"),
            (&mut cleanup.trim, "Trim margins"),
            (&mut cleanup.sharpen, "Sharpen"),
            (&mut cleanup.skip_blank, "Remove blank pages"),
        ] {
            ui.checkbox(setting, label);
        }
        if cleanup.skip_blank {
            w.scanner.skip_blank_backs = false;
        }
        theme::separate_sections(ui);
        ui.label(theme::emphasis("Orientation"));
        ui.checkbox(&mut cleanup.mirror, "Flip horizontally");
        ui.checkbox(&mut cleanup.flip, "Flip vertically");
        theme::separate_sections(ui);
        if cleanup.color_profile.is_some() {
            ui.label(theme::muted("Scanner color correction enabled"));
        }
        color::controls(ui, cleanup, &mut w.edits.focus_curve);
        if ui.add(theme::quiet("Reset adjustments")).clicked() {
            *cleanup = Cleanup::default();
        }
        let enabled = w.can_adjust();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(enabled, theme::button("Apply selection"))
                .clicked()
            {
                w.adjust(ui.ctx(), false);
            }
            if ui.add_enabled(enabled, theme::quiet("Apply all")).clicked() {
                w.adjust(ui.ctx(), true);
            }
        });
        ui.label(theme::muted(
            "New scans use these settings. Undo restores the original pages.",
        ));
    });
}

pub(super) fn dialogs(w: &mut Workspace, ui: &mut egui::Ui) {
    profiles::show(w, ui);
    reading::show(w, ui);
}
