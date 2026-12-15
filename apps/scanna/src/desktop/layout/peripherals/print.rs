mod defaults;
#[cfg(test)]
mod interaction;
mod preview;
mod scope;
#[cfg(test)]
mod tests;

use crate::{
    desktop::{Workspace, theme, workspace::PrintScope},
    printer::Orientation,
};
pub(in crate::desktop) use defaults::PRINT_WINDOW;
use defaults::*;
use eframe::egui;

pub(super) fn draw(workspace: &mut Workspace, parent: &mut egui::Ui) {
    let active = workspace.worker.is_none();
    let close = super::super::auxiliary(parent, PRINT_WINDOW, WINDOW_SIZE, |ui| {
        content(workspace, ui, active);
    });
    if close || !workspace.printer.visible {
        workspace.printer.viewer = Default::default();
        workspace.printer.visible = false;
    }
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let wide = ui.available_width() >= SETTINGS_WIDTH + COLUMN_GAP + PREVIEW_WIDTH;
    let mut expanded = workspace.printer.viewer.preview_only;
    let mut shortcut = None;
    if !crate::desktop::layout::popup_open(ui.ctx()) {
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::ALT, egui::Key::V)) {
            expanded = !expanded;
        }
        if active {
            shortcut = scope::take_shortcut(ui);
        }
        if shortcut.is_some() {
            expanded = false;
        }
    }
    workspace.printer.viewer.preview_only = expanded;
    let roomy = ui.available_height()
        >= WINDOW_SIZE[1] - super::super::TITLE_HEIGHT - 2. * f32::from(theme::PADDING);
    if roomy {
        ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE * 2.;
    }
    let height = (ui.available_height() - theme::CONTROL_HEIGHT - ui.spacing().item_spacing.y)
        .max(theme::FIELD_HEIGHT);
    let (body, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let mut panel = |key, rect| {
        let mut pane = ui.new_child(egui::UiBuilder::new().id_salt(key).max_rect(rect));
        pane.shrink_clip_rect(rect);
        pane.spacing_mut().item_spacing.y = if roomy {
            theme::SECTION_SPACE
        } else {
            theme::ITEM_SPACE
        };
        pane
    };
    let count = if expanded {
        workspace.printer.scope.count(workspace)
    } else {
        let mut area = body;
        if wide {
            area.set_width(SETTINGS_WIDTH);
        }
        let fields = &mut panel("print-controls", area);
        egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .show(fields, |ui| {
                let count = ui
                    .add_enabled_ui(active, |ui| settings(workspace, ui, shortcut, roomy))
                    .inner;
                theme::separate_sections(ui);
                super::status(workspace, ui);
                count
            })
            .inner
    };
    if wide || expanded {
        let mut area = body;
        if !expanded {
            area.min.x += SETTINGS_WIDTH + COLUMN_GAP;
        }
        preview::draw(workspace, &mut panel("print-image", area));
    } else {
        workspace.printer.viewer.select(None, 0);
    }
    let queue = workspace.printer.selected();
    let ready = active && count > 0 && queue.is_some_and(|q| !q.state.rejects_jobs());
    let action = if queue.is_some_and(|q| q.state.delayed()) {
        "Queue job"
    } else {
        "Print"
    };
    theme::action_row(ui, |ui| {
        let pages = if count == 1 { "page" } else { "pages" };
        let copies = workspace.printer.copies;
        let unit = if copies == 1 { "copy" } else { "copies" };
        ui.label(theme::muted(format!("{count} {pages} × {copies} {unit}")));
        ui.add_space(theme::SECTION_SPACE * 2.);
        let link = if wide { "Enlarge preview" } else { "Preview" };
        if !expanded
            && ui
                .link(theme::caption(ui, link, egui::Key::V))
                .on_hover_text("Switch between settings and preview")
                .clicked()
        {
            workspace.printer.viewer.preview_only = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if expanded {
                if ui.add(theme::primary(ui, "Back to settings")).clicked() {
                    workspace.printer.viewer.preview_only = false;
                }
            } else if ui.add_enabled(ready, theme::primary(ui, action)).clicked() {
                workspace.run_print(ui.ctx());
            }
            if ui.add(theme::quiet("Close")).clicked() {
                workspace.printer.visible = false;
            }
        });
    });
}

fn settings(
    workspace: &mut Workspace,
    ui: &mut egui::Ui,
    shortcut: Option<PrintScope>,
    roomy: bool,
) -> usize {
    let gap = if roomy {
        theme::SECTION_SPACE * 2.
    } else {
        theme::SECTION_SPACE
    };
    let label = if roomy {
        ui.horizontal(|ui| ui.label(theme::emphasis("Printer").heading()))
            .inner
    } else {
        ui.label(theme::emphasis("Printer"))
    };
    ui.horizontal(|ui| {
        let printer = &mut workspace.printer;
        let name = printer
            .devices
            .iter()
            .find(|queue| printer.selection.as_ref() == Some(&queue.printer.name))
            .map_or("Select a printer", |queue| queue.printer.name.as_str());
        let width = (ui.available_width() - theme::button_width(ui, "Refresh")).max(MINIMUM_COLUMN);
        egui::ComboBox::from_id_salt("print-device")
            .width(width)
            .selected_text(name)
            .truncate()
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for device in &printer.devices {
                    let queue = &device.printer.name;
                    let selected = printer.selection.as_ref() == Some(queue);
                    if ui
                        .selectable_label(selected, queue)
                        .on_hover_text(device.state.label())
                        .clicked()
                    {
                        printer.selection = Some(queue.clone());
                    }
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(name);
        if ui.add(theme::quiet("Refresh")).clicked() {
            workspace.refresh_printers(ui.ctx());
        }
    });
    if let Some(queue) = workspace.printer.selected() {
        let condition = queue.state.label();
        let summary = match queue.jobs {
            None => condition.to_owned(),
            Some(1) => format!("{condition}  ·  1 job"),
            Some(jobs) => format!("{condition}  ·  {jobs} jobs"),
        };
        if queue.state.rejects_jobs() {
            theme::feedback(ui, "", Some(&summary));
        } else if queue.state.delayed() {
            theme::feedback(
                ui,
                &format!("{summary}  ·  The job may wait in the queue."),
                None,
            );
        } else {
            theme::feedback(ui, &summary, None);
        }
    } else {
        let missing =
            workspace.printer.selection.is_some() && !workspace.printer.devices.is_empty();
        theme::feedback(
            ui,
            "",
            missing.then_some("The previous printer is unavailable. Choose a printer."),
        );
    }
    ui.add_space(gap);
    let count = scope::draw(workspace, ui, shortcut);
    ui.add_space(gap);
    ui.horizontal_wrapped(|ui| {
        let orientation = ui.label(theme::emphasis("Orientation"));
        egui::ComboBox::from_id_salt("print-orientation")
            .selected_text(workspace.printer.orientation.label())
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for choice in Orientation::ALL {
                    ui.selectable_value(&mut workspace.printer.orientation, choice, choice.label());
                }
            })
            .response
            .labelled_by(orientation.id);
        ui.add_space(gap);
        let copies = ui.label(theme::emphasis("Copies"));
        ui.add(egui::DragValue::new(&mut workspace.printer.copies).range(1..=MAX_COPIES))
            .labelled_by(copies.id);
    });
    count
}
