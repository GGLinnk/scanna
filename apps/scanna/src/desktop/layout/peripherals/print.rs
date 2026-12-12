use eframe::egui;

use crate::{
    desktop::{Workspace, theme},
    printer::Orientation,
};

const PRINT_FORM_WIDTH: f32 = 440.0;
const MAX_COPIES: u16 = 999;

pub(super) fn draw(workspace: &mut Workspace, parent: &mut egui::Ui) {
    let active = workspace.worker.is_none();
    let modal = egui::Modal::new(egui::Id::unique("print-settings")).show(parent.ctx(), |ui| {
        ui.set_width(PRINT_FORM_WIDTH);
        ui.heading("Print document");
        ui.add_space(8.0);
        ui.add_enabled_ui(active, |ui| settings(workspace, ui));
        super::status(workspace, ui);
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    active && !workspace.printer.devices.is_empty(),
                    theme::primary("Print"),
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
    if active && modal.should_close() {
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
            format!("All ({})", workspace.document.pages().len()),
        );
        ui.selectable_value(&mut workspace.printer.selected_only, true, "Selected page");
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
