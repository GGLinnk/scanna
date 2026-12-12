use eframe::egui::{self, Align, Layout, RichText};

use crate::{
    desktop::{Workspace, theme},
    document::ExportFormat,
    printer,
};

use super::preview::scanner_mark;

pub(super) fn toolbar(
    workspace: &mut Workspace,
    ui: &mut egui::Ui,
    frame: &eframe::Frame,
    active: bool,
) {
    ui.horizontal(|ui| {
        scanner_mark(ui, 30.0);
        ui.label(RichText::new("Scanna").size(22.0).strong());
        ui.separator();
        if ui
            .add_enabled(active, theme::button("Import images"))
            .on_hover_text(shortcut(egui::Key::O))
            .clicked()
        {
            workspace.choose_images(frame, ui.ctx());
        }
        let has_pages = !workspace.document.pages().is_empty();
        if ui
            .add_enabled(
                active && has_pages && printer::AVAILABLE,
                theme::button("Print"),
            )
            .on_hover_text(shortcut(egui::Key::P))
            .on_disabled_hover_text("Printing requires a document and a supported printer backend.")
            .clicked()
        {
            workspace.open_printer(ui.ctx());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let export_hint = match workspace.export_format {
                ExportFormat::Pdf => "Export all pages as one PDF",
                ExportFormat::Tiff => "Export all pages as one TIFF",
                ExportFormat::Png | ExportFormat::Jpeg => "Export the selected page",
            };
            if ui
                .add_enabled(active && has_pages, theme::button("Export"))
                .on_hover_text(format!("{export_hint} ({})", shortcut(egui::Key::S)))
                .on_disabled_hover_text("Scan or import a page to export it.")
                .clicked()
            {
                workspace.export(frame, ui.ctx());
            }
            egui::Frame::new()
                .fill(theme::BACKGROUND)
                .corner_radius(6)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(3)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.add_enabled_ui(active, |ui| {
                        for format in ExportFormat::ALL.into_iter().rev() {
                            ui.selectable_value(
                                &mut workspace.export_format,
                                format,
                                format.label(),
                            );
                        }
                    });
                });
            ui.label(theme::muted("File format"));
        });
    });
}

pub(super) fn shortcut(key: egui::Key) -> String {
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key)
        .format(&egui::ModifierNames::NAMES, cfg!(target_os = "macos"))
}

pub(super) fn status(workspace: &mut Workspace, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if let Some(worker) = &workspace.worker {
            ui.add(egui::Spinner::new().size(14.0));
            ui.label(worker.label());
            return;
        }
        if !workspace.status.details.is_empty() && ui.small_button("Details").clicked() {
            workspace.show_details = true;
        }
        if workspace.removed_page.is_some() && ui.small_button("Undo removal").clicked() {
            workspace.undo_remove(ui.ctx());
        }
        let tint = if workspace.status.success {
            theme::SUCCESS
        } else if !workspace.status.details.is_empty() {
            theme::ERROR
        } else {
            theme::MUTED
        };
        let message = if workspace.status.text.is_empty() {
            "Ready"
        } else {
            &workspace.status.text
        };
        ui.add(egui::Label::new(RichText::new(message).color(tint)).truncate())
            .on_hover_text(message);
    });
}

pub(super) fn dialogs(workspace: &mut Workspace, ui: &mut egui::Ui) {
    if workspace.show_details {
        let modal = egui::Modal::new(egui::Id::unique("operation-details")).show(ui, |ui| {
            ui.set_width(440.0);
            ui.heading(&workspace.status.text);
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for detail in &workspace.status.details {
                        ui.add(egui::Label::new(detail).selectable(true).wrap());
                        ui.separator();
                    }
                });
            ui.add(theme::button("Close")).clicked()
        });
        if modal.inner || modal.should_close() {
            workspace.show_details = false;
        }
    }
    if workspace.close_dialog {
        let modal = egui::Modal::new(egui::Id::unique("close-document")).show(ui, |ui| {
            ui.heading("Close without exporting?");
            ui.label("The current pages and edits will be discarded.");
            ui.horizontal(|ui| {
                if ui.add(theme::button("Keep editing")).clicked() {
                    workspace.close_dialog = false;
                }
                if ui.add(theme::button("Discard and close")).clicked() {
                    workspace.close(ui.ctx());
                }
            });
        });
        if modal.should_close() {
            workspace.close_dialog = false;
        }
    }
}
