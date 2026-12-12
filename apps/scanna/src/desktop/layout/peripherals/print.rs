use eframe::egui;

use crate::{
    desktop::{Workspace, theme},
    printer::Orientation,
};

const MAX_COPIES: u16 = 999;

pub(super) fn draw(workspace: &mut Workspace, parent: &mut egui::Ui) {
    let active = workspace.worker.is_none();
    let close = super::super::auxiliary(parent, "Print document", [502., 410.], |ui| {
        ui.heading("Print document");
        ui.add_space(8.0);
        ui.add_enabled_ui(active, |ui| settings(workspace, ui));
        super::status(workspace, ui);
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    active
                        && !workspace.printer.devices.is_empty()
                        && workspace.document.page().is_some(),
                    theme::primary(ui, "Print"),
                )
                .clicked()
            {
                workspace.run_print(ui.ctx());
            }
            if ui.add_enabled(active, theme::button("Close")).clicked() {
                workspace.printer.visible = false;
            }
        });
    });
    if close {
        workspace.printer.visible = false;
    }
}

fn settings(workspace: &mut Workspace, ui: &mut egui::Ui) {
    ui.label("Printer");
    ui.horizontal(|ui| {
        let label = workspace
            .printer
            .devices
            .get(workspace.printer.device)
            .map_or("Select a printer", |printer| printer.name.as_str());
        egui::ComboBox::from_id_salt("print-device")
            .width(310.0)
            .selected_text(label)
            .show_ui(ui, |ui| {
                for (index, printer) in workspace.printer.devices.iter().enumerate() {
                    ui.selectable_value(&mut workspace.printer.device, index, &printer.name);
                }
            });
        if ui.button("Refresh").clicked() {
            workspace.refresh_printers(ui.ctx());
        }
    });
    ui.horizontal(|ui| {
        ui.label("Pages");
        ui.selectable_value(
            &mut workspace.printer.selected_only,
            false,
            if workspace.edits.marked.is_empty() {
                format!("All ({})", workspace.document.pages().len())
            } else {
                format!("Selection ({})", workspace.edits.marked.len())
            },
        );
        ui.selectable_value(&mut workspace.printer.selected_only, true, "Current page");
    });
    ui.horizontal(|ui| {
        ui.label("Orientation");
        egui::ComboBox::from_id_salt("print-orientation")
            .selected_text(workspace.printer.orientation.label())
            .show_ui(ui, |ui| {
                for choice in Orientation::ALL {
                    ui.selectable_value(&mut workspace.printer.orientation, choice, choice.label());
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Copies");
        ui.add(egui::DragValue::new(&mut workspace.printer.copies).range(1..=MAX_COPIES));
    });
}
