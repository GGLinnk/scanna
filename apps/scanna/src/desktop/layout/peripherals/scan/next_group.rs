//! Assign future scans separately from edits to existing document pages.

use super::defaults::{EXISTING_GROUP_ROWS, NEXT_GROUP_SIZE, NEXT_GROUP_WINDOW};
use crate::desktop::{Workspace, layout, theme};
use eframe::egui;
use scanna::GroupName;

#[cfg(test)]
mod tests;

impl Workspace {
    pub(in crate::desktop::layout) fn open_next_group(&mut self, ctx: &egui::Context) {
        if self.scanner.group_draft.is_some() {
            layout::focus(ctx, NEXT_GROUP_WINDOW);
        } else if !self.scanner_busy() {
            self.scanner.begin_group_edit();
            ctx.request_repaint();
        }
    }
}

pub(in crate::desktop::layout::peripherals) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(mut name) = workspace.scanner.group_draft.take() else {
        return;
    };
    let mut done = false;
    let close = layout::auxiliary(parent, NEXT_GROUP_WINDOW, NEXT_GROUP_SIZE, |ui| {
        done = content(workspace, ui, &mut name);
    });
    if !close && !done {
        workspace.scanner.group_draft = Some(name);
    }
}

fn name_field(workspace: &Workspace, ui: &mut egui::Ui, draft: &mut String) -> egui::Response {
    let label = ui
        .horizontal(|ui| {
            let prompt = ui.label(theme::emphasis("Group name"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if workspace.scanner.timer_paused() {
                    ui.label(theme::muted("Timer paused"));
                }
            });
            prompt.id
        })
        .inner;
    ui.add_sized(
        [ui.available_width(), theme::FIELD_HEIGHT],
        theme::field(draft)
            .id_salt("next-scan-group")
            .hint_text("Leave empty for no group"),
    )
    .labelled_by(label)
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, draft: &mut String) -> bool {
    let Some(session) = workspace.series() else {
        return true;
    };
    ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE;
    let field = name_field(workspace, ui, draft);
    let next = GroupName::new(draft);
    let active = !workspace.scanner_busy();
    let ready = active && next != session.group();
    let text = if !active {
        "Wait for the current operation to finish."
    } else if next.is_none() {
        "New pages will be ungrouped."
    } else {
        "Pages already scanned will keep their groups."
    };
    ui.label(theme::muted(text));
    let mut apply = field.lost_focus()
        && !crate::desktop::layout::popup_open(ui.ctx())
        && ui.input(|input| input.key_pressed(egui::Key::Enter));
    if ui.ctx().memory(|memory| memory.focused().is_none())
        && !crate::desktop::layout::popup_open(ui.ctx())
    {
        field.request_focus();
    }
    let mut cancel = false;
    ui.add_space((ui.available_height() - theme::CONTROL_HEIGHT).max(0.));
    theme::action_row(ui, |ui| {
        if workspace
            .document
            .pages()
            .iter()
            .any(|page| page.group().is_some())
        {
            ui.menu_button("Existing groups", |ui| {
                theme::menu_list(ui);
                ui.set_max_width(NEXT_GROUP_SIZE[0] - 4. * f32::from(theme::PADDING));
                let row_height = theme::CONTROL_HEIGHT + ui.spacing().item_spacing.y;
                egui::ScrollArea::vertical()
                    .max_height(EXISTING_GROUP_ROWS * row_height - ui.spacing().item_spacing.y)
                    .show(ui, |ui| {
                        for (name, _) in workspace.document.group_counts() {
                            if ui
                                .add(
                                    egui::Button::selectable(draft.trim() == name, name).truncate(),
                                )
                                .on_hover_text(name)
                                .clicked()
                            {
                                name.clone_into(draft);
                                ui.close();
                                field.request_focus();
                            }
                        }
                    });
            });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            apply |= ui.add_enabled(ready, theme::primary(ui, "Apply")).clicked();
            cancel = ui.add(theme::quiet("Cancel")).clicked();
        });
    });
    if apply && ready && !cancel {
        workspace.scanner.apply_group_edit(draft);
        return true;
    }
    cancel
}
