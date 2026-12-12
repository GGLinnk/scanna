use super::{FileMode, auxiliary, focus};
use crate::desktop::{Workspace, theme};
use eframe::egui;
use scanna::ExportFormat;
use zeroize::Zeroizing;

const TITLE: &str = "Password-protected PDF";

#[derive(Default)]
pub(in crate::desktop) struct Protection {
    password: Zeroizing<String>,
    confirmation: Zeroizing<String>,
    searchable: bool,
}

impl Workspace {
    pub(super) fn open_protection(&mut self, ctx: &egui::Context) {
        if self.protection.is_some() {
            focus(ctx, TITLE);
            return;
        }
        self.protection = Some(Protection {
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
    let closed = auxiliary(ui, TITLE, [472., 312.], |ui| {
        ui.label("The password applies to this export only.");
        ui.add_space(6.);
        ui.label(theme::muted("Opening password"));
        ui.add(
            egui::TextEdit::singleline(&mut *form.password)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.label(theme::muted("Repeat password"));
        ui.add(
            egui::TextEdit::singleline(&mut *form.confirmation)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.checkbox(&mut form.searchable, "Include searchable text");
        let valid = ExportFormat::valid_password(&form.password);
        let same = form.password == form.confirmation;
        if !valid && !form.password.is_empty() {
            ui.colored_label(
                theme::palette(ui.ctx()).error,
                "Use 1 to 127 bytes without control characters.",
            );
        } else if !form.confirmation.is_empty() && !same {
            ui.colored_label(theme::palette(ui.ctx()).error, "The passwords differ.");
        }
        let ready = valid && same && w.files.is_none() && !w.busy() && w.document.page().is_some();
        if ui
            .add_enabled(ready, theme::primary(ui, "Choose destination…"))
            .clicked()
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
        w.open_owned(
            FileMode::Export(
                format,
                w.output_pages(),
                Some(form.password),
                w.scanner.options.encoding.clone(),
            ),
            ui.ctx(),
            owner,
        );
    } else if !closed {
        w.protection = Some(form);
    }
}
