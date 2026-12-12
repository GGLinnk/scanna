mod color;
mod naming;
mod profiles;
use crate::desktop::{Workspace, theme};
use eframe::egui::{self, RichText};
use scanna::{Cleanup, Tone};

pub(super) fn adjustments(w: &mut Workspace, ui: &mut egui::Ui) {
    let active = w.worker.is_none() && w.scanner.series_pages().is_none();
    ui.add_enabled_ui(active, |ui| {
        let cleanup = &mut w.scanner.options.cleanup;
        ui.label(RichText::new("Color treatment").strong());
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
        ui.spacing_mut().slider_width = (ui.available_width() - 54.).max(60.);
        ui.label(theme::muted("Brightness"));
        ui.add(egui::Slider::new(
            &mut cleanup.brightness,
            -Cleanup::MAX_BRIGHTNESS..=Cleanup::MAX_BRIGHTNESS,
        ));
        ui.label(theme::muted("Contrast"));
        ui.add(egui::Slider::new(
            &mut cleanup.contrast,
            -Cleanup::MAX_CONTRAST..=Cleanup::MAX_CONTRAST,
        ));
        ui.separator();
        for (setting, label) in [
            (&mut cleanup.white_balance, "White balance"),
            (&mut cleanup.auto_orient, "Orient printed pages"),
            (&mut cleanup.deskew, "Straighten text"),
            (&mut cleanup.trim, "Trim margins"),
            (&mut cleanup.sharpen, "Sharpen"),
            (&mut cleanup.mirror, "Flip horizontally"),
            (&mut cleanup.flip, "Flip vertically"),
            (&mut cleanup.skip_blank, "Remove blank pages"),
        ] {
            ui.checkbox(setting, label);
        }
        if cleanup.color_profile.is_some() {
            ui.label(theme::muted("Scanner color correction enabled"));
        }
        color::controls(ui, cleanup);
        if ui.add(theme::quiet("Reset adjustments")).clicked() {
            *cleanup = Cleanup::default();
        }
        let enabled = w.document.page().is_some() && *cleanup != Cleanup::default();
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

impl Workspace {
    pub(super) fn open_group(&mut self, ctx: &egui::Context) {
        if self.edits.group_dialog {
            super::focus(ctx, "Group pages");
        } else {
            self.edits.group.clear();
            self.edits.group_dialog = true;
        }
    }
}

pub(super) fn dialogs(w: &mut Workspace, ui: &mut egui::Ui) {
    profiles::show(w, ui);
    if w.edits.group_dialog {
        let close = super::auxiliary(ui, "Group pages", [410., 190.], |ui| {
            let enabled = w.worker.is_none() && w.document.page().is_some();
            let count = w.indices().len();
            ui.label(if count == 1 {
                "1 page selected".to_owned()
            } else {
                format!("{count} pages selected")
            });
            let field = ui.add(
                egui::TextEdit::singleline(&mut w.edits.group)
                    .hint_text("Group name")
                    .desired_width(f32::INFINITY),
            );
            // Enter surrenders the text field's focus. Test it before restoring focus.
            let submit = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !submit && ui.ctx().memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let name = w.edits.group.trim().to_owned();
            ui.horizontal(|ui| {
                if (ui
                    .add_enabled(enabled && !name.is_empty(), theme::primary(ui, "Group"))
                    .clicked()
                    || submit)
                    && enabled
                    && !name.is_empty()
                {
                    w.group_pages(&name);
                    w.edits.group_dialog = false;
                }
                if ui.add(theme::quiet("Cancel")).clicked() {
                    w.edits.group_dialog = false;
                }
            });
        });
        if close {
            w.edits.group_dialog = false;
        }
    }
    if let Some(text) = &mut w.edits.text {
        let close = super::auxiliary(ui, "Recognized text", [580., 460.], |ui| {
            if text.trim().is_empty() {
                ui.label("No printed Latin text detected.");
            }
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - 56.).max(60.))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .desired_width(f32::INFINITY)
                            .desired_rows(9),
                    );
                });
            ui.horizontal(|ui| {
                if ui.add(theme::primary(ui, "Copy text")).clicked() {
                    ui.ctx().copy_text(text.clone());
                }
            });
        });
        if close {
            w.edits.text = None;
        }
    }
}
