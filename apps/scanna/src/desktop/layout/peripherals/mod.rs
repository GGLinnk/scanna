mod print;
pub(in crate::desktop) use print::PRINT_WINDOW;
pub(super) mod scan;
pub(in crate::desktop) use scan::AreaDraft;

use eframe::egui;

use crate::desktop::{Workspace, theme};

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui) {
    scan::area_window(workspace, ui);
    scan::group_window(workspace, ui);
    if workspace.printer.visible {
        print::draw(workspace, ui);
    }
}

fn status(workspace: &Workspace, ui: &mut egui::Ui) {
    if let Some(worker) = &workspace.worker {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(worker.label());
        });
    } else if !workspace.status.text.is_empty() {
        ui.label(&workspace.status.text);
        if !workspace.status.details.is_empty() {
            egui::CollapsingHeader::new("Details").show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(100.0)
                    .show(ui, |ui| {
                        for detail in &workspace.status.details {
                            ui.add(
                                egui::Label::new(theme::muted(detail))
                                    .selectable(true)
                                    .wrap(),
                            );
                        }
                    });
            });
        }
    }
}
