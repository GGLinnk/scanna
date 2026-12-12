use super::{FileMode, auxiliary, focus};
use crate::desktop::{Workspace, theme};
use eframe::egui;
use scanna::ExportFormat;
use zeroize::Zeroizing;

pub(super) const DESTINATION: &str = "Save protected PDF";
pub(super) const FOLDER: &str = "Save protected PDFs";
const TITLE: &str = "Password-protected PDF";

#[derive(Default)]
pub(in crate::desktop) struct Protection {
    password: Zeroizing<String>,
    confirmation: Zeroizing<String>,
    searchable: bool,
    per_group: bool,
    max_pages: usize,
    initial_focus: bool,
}

impl Workspace {
    pub(super) fn open_protection(&mut self, ctx: &egui::Context) {
        for title in [DESTINATION, FOLDER] {
            if self.has_file_window(title) {
                focus(ctx, title);
                return;
            }
        }
        if self.protection.is_some() {
            focus(ctx, TITLE);
            return;
        }
        self.protection = Some(Protection {
            initial_focus: true,
            per_group: self.scanner.options.batch.per_group,
            max_pages: self.scanner.options.batch.max_pages,
            searchable: self.export_format == ExportFormat::SearchablePdf,
            ..Default::default()
        });
    }
}

pub(super) fn draw(w: &mut Workspace, ui: &mut egui::Ui) {
    let Some(mut form) = w.protection.take() else {
        return;
    };
    let mut owner = None;
    let closed = auxiliary(ui, TITLE, [490., 370.], |ui| {
        ui.label("The password applies to this export only.");
        ui.add_space(6.);
        ui.label(theme::muted("Opening password"));
        let first = ui.add(
            theme::field(&mut *form.password)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut form.initial_focus) {
            first.request_focus();
        }
        ui.label(theme::muted("Repeat password"));
        let second = ui.add(
            theme::field(&mut *form.confirmation)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        if first.lost_focus() && enter {
            second.request_focus();
        }
        ui.checkbox(&mut form.searchable, "Include searchable text");
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::G)) {
            form.per_group = !form.per_group;
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut form.per_group, "Split by group")
                .on_hover_text("One PDF per group (Alt+G)");
            ui.add_space(theme::SECTION_SPACE);
            ui.label("Pages per PDF");
            ui.add(egui::DragValue::new(&mut form.max_pages).range(0..=99999));
            ui.label(theme::muted("0 for all"));
        });
        let batch = form.per_group || form.max_pages != 0;
        let valid = ExportFormat::valid_password(&form.password);
        let same = form.password == form.confirmation;
        if !valid && !form.password.is_empty() {
            ui.colored_label(
                theme::palette(ui.ctx()).error,
                "Use 1 to 127 UTF-8 bytes after normalization.",
            );
        } else if !form.confirmation.is_empty() && !same {
            ui.colored_label(theme::palette(ui.ctx()).error, "The passwords differ.");
        } else {
            ui.label(theme::muted(if batch {
                "Only protected PDFs will be saved. File names remain visible."
            } else {
                "Extra copies and contact sheets are excluded."
            }));
        }
        let ready = valid
            && same
            && !w.has_file_window(DESTINATION)
            && !w.has_file_window(FOLDER)
            && !w.busy()
            && w.document.page().is_some();
        if ui
            .add_enabled(
                ready,
                theme::primary(
                    ui,
                    if batch {
                        "Choose folder…"
                    } else {
                        "Choose destination…"
                    },
                ),
            )
            .clicked()
            || (ready && second.lost_focus() && enter)
        {
            owner = Some(ui.input(|i| i.viewport().clone()));
        }
    });
    if let Some(owner) = owner {
        let format = if form.searchable {
            ExportFormat::SearchablePdf
        } else {
            ExportFormat::Pdf
        };
        let pages = w.output_pages();
        let mode = if form.per_group || form.max_pages != 0 {
            let mut profile = w.scanner.profile();
            profile.format = format;
            profile.batch.per_group = form.per_group;
            profile.batch.max_pages = form.max_pages;
            profile.batch.copies.clear();
            profile.batch.contact_sheet = None;
            FileMode::Batch(
                pages,
                Box::new(profile),
                w.output_profile_name(),
                Some(form.password),
            )
        } else {
            FileMode::Export(
                format,
                pages,
                Some(form.password),
                w.scanner.options.export.clone(),
            )
        };
        w.open_owned(mode, ui.ctx(), owner);
    } else if !closed {
        w.protection = Some(form);
    }
}
