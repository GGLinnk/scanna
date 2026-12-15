//! Assign future scans separately from edits to existing document pages.

use super::defaults::{EXISTING_GROUP_ROWS, FILE_GROUP_SIZE, NEXT_GROUP_SIZE, NEXT_GROUP_WINDOW};
use crate::desktop::{Workspace, layout, theme, workspace::GroupDraft};
use eframe::egui;
use scanna::{CaptureGroup, ScanProfile};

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
    let size = if workspace.scanner.file_source() {
        FILE_GROUP_SIZE
    } else {
        NEXT_GROUP_SIZE
    };
    let close = layout::auxiliary(parent, NEXT_GROUP_WINDOW, size, |ui| {
        done = content(workspace, ui, &mut name);
    });
    if !close && !done {
        workspace.scanner.group_draft = Some(name);
    }
}

fn use_file_groups(ui: &mut egui::Ui, draft: &mut GroupDraft, shortcut: bool) -> egui::Response {
    let mut choice = ui.checkbox(&mut draft.from_file, "Use file groups");
    if shortcut && layout::alt_shortcut(ui, egui::Key::F) {
        draft.from_file = !draft.from_file;
        choice.mark_changed();
    }
    let hint = "Keep the original group of each page. Turn this off to enter one name or leave all pages ungrouped.";
    if shortcut {
        choice.on_hover_text(format!("{hint} (Alt+F)"))
    } else {
        choice.on_hover_text(hint)
    }
}

fn name_field(
    ui: &mut egui::Ui,
    label: egui::Id,
    draft: &mut GroupDraft,
    focus: bool,
) -> egui::Response {
    let field = ui
        .add_enabled_ui(!draft.from_file, |ui| {
            let mut hidden = String::new();
            let (text, hint) = if draft.from_file {
                (&mut hidden, "From each page")
            } else {
                (&mut draft.name, "Leave empty for no group")
            };
            ui.add_sized(
                [ui.available_width(), theme::FIELD_HEIGHT],
                theme::field(text)
                    .id_salt("capture-group-name")
                    .hint_text(hint),
            )
            .labelled_by(label)
        })
        .inner;
    if focus && field.enabled() {
        field.request_focus();
    }
    field
}

pub(super) fn file_group(ui: &mut egui::Ui, profile: &mut ScanProfile) {
    let mut draft = GroupDraft::new(profile, true);
    let (label, switched) = theme::action_row(ui, |ui| {
        let label = ui.label(theme::emphasis("Group"));
        let switched = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                use_file_groups(ui, &mut draft, false).changed()
            })
            .inner;
        (label.id, switched)
    })
    .inner;
    let field = name_field(ui, label, &mut draft, switched);
    if switched || field.changed() {
        if !draft.from_file && !draft.name.trim().is_empty() {
            // Keep spaces typed between words until the user finishes editing.
            profile.group = draft.name;
        } else {
            profile.set_capture_group(draft.choice());
        }
    }
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, draft: &mut GroupDraft) -> bool {
    let Some(session) = workspace.series() else {
        return true;
    };
    ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE;
    let file = workspace.scanner.file_source();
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
    let switch = file.then(|| use_file_groups(ui, draft, true));
    let idle =
        ui.ctx().memory(|memory| memory.focused().is_none()) && !layout::popup_open(ui.ctx());
    if idle
        && draft.from_file
        && let Some(control) = &switch
    {
        control.request_focus();
    }
    let field = name_field(
        ui,
        label,
        draft,
        idle || switch.is_some_and(|r| r.changed()),
    );
    let current = if file {
        session.profile().capture_group()
    } else {
        session
            .group()
            .map_or(CaptureGroup::Ungrouped, CaptureGroup::Named)
    };
    let active = !workspace.scanner_busy();
    let ready = active && draft.choice() != current;
    let text = if !active {
        "Wait for the current operation to finish."
    } else {
        match draft.choice() {
            CaptureGroup::FromSource => "New pages will keep their groups from the file.",
            CaptureGroup::Ungrouped => "New pages will be ungrouped.",
            CaptureGroup::Named(_) => "Pages already scanned will keep their groups.",
        }
    };
    ui.label(theme::muted(text));
    let mut apply = (field.lost_focus()
        && !layout::popup_open(ui.ctx())
        && ui.input(|input| input.key_pressed(egui::Key::Enter)))
        || layout::alt_shortcut(ui, egui::Key::A);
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
                                    egui::Button::selectable(
                                        !draft.from_file && draft.name.trim() == name,
                                        name,
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(name)
                                .clicked()
                            {
                                name.clone_into(&mut draft.name);
                                draft.from_file = false;
                                ui.close();
                                field.request_focus();
                            }
                        }
                    });
            });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            apply |= ui
                .add_enabled(ready, theme::primary(ui, "Apply"))
                .on_hover_text("Apply to future scans (Alt+A)")
                .clicked();
            cancel = ui.add(theme::quiet("Cancel")).clicked();
        });
    });
    if apply && ready && !cancel {
        workspace.scanner.apply_group_edit(draft);
        return true;
    }
    cancel
}
