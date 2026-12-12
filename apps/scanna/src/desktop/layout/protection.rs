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
    let mut submit = false;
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
                theme::ERROR,
                "Use 1 to 127 bytes without control characters.",
            );
        } else if !form.confirmation.is_empty() && !same {
            ui.colored_label(theme::ERROR, "The passwords differ.");
        }
        let ready = valid && same && !w.busy() && w.document.page().is_some();
        submit = ui
            .add_enabled(ready, theme::primary("Choose destination…"))
            .clicked();
    });
    if !closed && submit {
        let format = if form.searchable {
            ExportFormat::SearchablePdf
        } else {
            ExportFormat::Pdf
        };
        w.open_files(
            FileMode::Export(format, w.output_pages(), Some(form.password)),
            ui.ctx(),
        );
    } else if !closed {
        w.protection = Some(form);
    }
}
