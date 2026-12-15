use super::defaults::{GROUP_SIZE, GROUP_WINDOW};
use crate::desktop::{Workspace, layout, theme};
use eframe::egui;
use scanna::GroupTarget;

#[cfg(test)]
mod tests;

impl Workspace {
    pub(in crate::desktop::layout) fn can_ungroup(&self) -> bool {
        self.indices().into_iter().any(|index| {
            self.document
                .pages()
                .get(index)
                .is_some_and(|page| page.group().is_some())
        })
    }

    pub(in crate::desktop::layout) fn ungroup(&mut self) {
        if let Some(target) = self.capture_group() {
            self.group_pages(&target, "");
        }
    }

    pub(super) fn capture_group(&self) -> Option<GroupTarget> {
        GroupTarget::capture(&self.document, &self.group_selection()?).ok()
    }

    pub(in crate::desktop) fn open_group(&mut self, ctx: &egui::Context) {
        if self.edits.group_target.is_some() {
            layout::focus(ctx, GROUP_WINDOW);
        } else {
            self.edits.group_name.clear();
            self.edits.group_target = self.capture_group();
        }
    }
}

pub(in crate::desktop::layout) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(mut target) = workspace.edits.group_target.take() else {
        return;
    };
    let mut done = false;
    let close = layout::auxiliary(parent, GROUP_WINDOW, GROUP_SIZE, |ui| {
        done = content(workspace, ui, &mut target);
    });
    if !close && !done {
        workspace.edits.group_target = Some(target);
    }
}

fn name_field(ui: &mut egui::Ui, target: &GroupTarget, name: &mut String) -> egui::Response {
    let label = ui
        .horizontal(|ui| {
            let prompt = ui.label(theme::emphasis("Group name"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let unit = if target.page_count() == 1 {
                    "Page"
                } else {
                    "Pages"
                };
                let pages = format!("{unit} {}", target.selection());
                ui.add(egui::Label::new(theme::muted(pages)).truncate());
            });
            prompt.id
        })
        .inner;
    ui.add_sized(
        [ui.available_width(), theme::FIELD_HEIGHT],
        theme::field(name).desired_width(f32::INFINITY),
    )
    .labelled_by(label)
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, target: &mut GroupTarget) -> bool {
    ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE;
    let field = name_field(ui, target, &mut workspace.edits.group_name);
    let current = workspace.group_selection();
    let stale = current
        .as_ref()
        .is_none_or(|pages| !target.matches(&workspace.document, pages));
    let name = workspace.edits.group_name.trim();
    let changed = target.would_change(name);
    let ready = !stale && workspace.worker.is_none() && !name.is_empty() && changed;
    if stale {
        let message = match current.as_ref() {
            None => "Select pages in the document to continue.".into(),
            Some(pages) if pages == target.selection() => "The selected pages have changed.".into(),
            Some(pages) => format!("Selection changed to {pages}"),
        };
        let text = egui::RichText::new(message).color(theme::palette(ui.ctx()).error);
        ui.add(egui::Label::new(text).truncate());
    } else {
        let message = if name.is_empty() {
            "Enter a group name."
        } else if !changed {
            "These pages already belong to this group."
        } else if workspace
            .document
            .pages()
            .iter()
            .any(|page| page.group() == Some(name))
        {
            "Add to the existing group."
        } else {
            "Create a group for these pages."
        };
        ui.label(theme::muted(message));
    }
    let mut submit = field.lost_focus()
        && !layout::popup_open(ui.ctx())
        && ui.input(|input| input.key_pressed(egui::Key::Enter));
    if !layout::popup_open(ui.ctx()) && ui.ctx().memory(|memory| memory.focused().is_none()) {
        field.request_focus();
    }
    let mut cancel = false;
    let mut update = false;
    let mut picked = None;
    ui.add_space((ui.available_height() - theme::CONTROL_HEIGHT).max(0.));
    theme::action_row(ui, |ui| {
        if stale && current.is_some() && workspace.worker.is_none() {
            update = ui
                .add(theme::quiet("Use selection").shortcut_text("Alt+U"))
                .clicked()
                || layout::alt_shortcut(ui, egui::Key::U);
        } else if !stale {
            picked = layout::existing_groups::pick(ui, &workspace.document, Some(name), &field);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            submit |= ui.add_enabled(ready, theme::primary(ui, "Group")).clicked();
            cancel = ui.add(theme::quiet("Cancel")).clicked();
        });
    });
    if let Some(picked) = picked {
        picked.clone_into(&mut workspace.edits.group_name);
        return false;
    }
    if update && let Some(next) = workspace.capture_group() {
        *target = next;
        field.request_focus();
        return false;
    }
    if cancel || !submit || !ready {
        return cancel;
    }
    let name = name.to_owned();
    workspace.group_pages(target, &name)
}
