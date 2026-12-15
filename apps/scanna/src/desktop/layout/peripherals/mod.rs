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

fn status(workspace: &mut Workspace, ui: &mut egui::Ui) {
    theme::action_row(ui, |ui| {
        if let Some(worker) = &workspace.worker {
            ui.spinner();
            ui.add(egui::Label::new(worker.label()).truncate());
        } else if !workspace.status.details.is_empty() {
            theme::info(ui, Some(&workspace.status.text));
            if ui.link("Details").clicked() {
                super::chrome::open_details(workspace, ui.ctx());
            }
        } else {
            ui.add(egui::Label::new(&workspace.status.text).truncate());
        }
    });
}
