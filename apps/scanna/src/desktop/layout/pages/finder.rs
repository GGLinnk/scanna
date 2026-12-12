use super::defaults::{FINDER_SIZE, FINDER_WINDOW};
use crate::desktop::{Workspace, layout, theme};
use eframe::egui::{self, Key, Modifiers};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(in crate::desktop) struct GroupFinder {
    filter: String,
    chosen: Option<String>,
}

impl Workspace {
    pub(in crate::desktop::layout) fn open_group_finder(&mut self, ctx: &egui::Context) {
        if self.edits.group_finder.is_some() {
            layout::focus(ctx, FINDER_WINDOW);
        } else {
            self.edits.group_finder = Some(GroupFinder::default());
        }
    }
}

pub(in crate::desktop::layout) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(mut finder) = workspace.edits.group_finder.take() else {
        return;
    };
    let mut done = false;
    let close = layout::auxiliary(parent, FINDER_WINDOW, FINDER_SIZE, |ui| {
        done = finder.content(workspace, ui);
    });
    if !close && !done {
        workspace.edits.group_finder = Some(finder);
    }
}

impl GroupFinder {
    fn content(&mut self, workspace: &mut Workspace, ui: &mut egui::Ui) -> bool {
        let groups = workspace.document.group_counts();
        let label = ui.label(theme::emphasis("Find a group"));
        let down = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown));
        let up = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp));
        let field = ui
            .add_sized(
                [ui.available_width(), theme::FIELD_HEIGHT],
                theme::field(&mut self.filter)
                    .hint_text("Filter by name")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        let mut submit = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        if ui.ctx().memory(|memory| memory.focused().is_none()) {
            field.request_focus();
        }
        let query = self.filter.trim().to_lowercase();
        let matches: Vec<_> = groups
            .into_iter()
            .filter(|(name, _)| query.is_empty() || name.to_lowercase().contains(&query))
            .collect();
        let height = (ui.available_height() - theme::CONTROL_HEIGHT - ui.spacing().item_spacing.y)
            .max(theme::FIELD_HEIGHT);
        let search = field.changed() || self.chosen.is_none();
        if search {
            self.chosen = matches.first().map(|(name, _)| (*name).to_owned());
        }
        // A different window can reorder or remove groups while this one is open.
        let mut row = matches
            .iter()
            .position(|(name, _)| Some(*name) == self.chosen.as_deref());
        if (up || down) && !matches.is_empty() {
            let last = matches.len() - 1;
            let index = if down {
                row.map_or(0, |i| (i + 1).min(last))
            } else {
                row.map_or(last, |i| i.saturating_sub(1))
            };
            self.chosen = Some(matches[index].0.to_owned());
            row = Some(index);
        }
        submit |= self.rows(ui, &matches, &mut row, height, search || up || down);
        let ready = row.is_some() && workspace.worker.is_none();
        let mut cancel = false;
        theme::action_row(ui, |ui| {
            if row.is_none() && !matches.is_empty() {
                ui.label(theme::muted("Group removed. Choose another."));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                submit |= ui
                    .add_enabled(ready, theme::primary(ui, "Select"))
                    .clicked();
                cancel = ui.add(theme::quiet("Cancel")).clicked();
            });
        });
        if cancel || !submit || !ready {
            return cancel;
        }
        self.chosen
            .as_deref()
            .is_some_and(|name| workspace.select_group(name, ui.ctx()))
    }

    fn rows(
        &mut self,
        ui: &mut egui::Ui,
        matches: &[(&str, usize)],
        row: &mut Option<usize>,
        height: f32,
        scroll: bool,
    ) -> bool {
        let mut submit = false;
        if matches.is_empty() {
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                ui.set_min_height(height);
                ui.label(theme::muted(if self.filter.trim().is_empty() {
                    "This document has no groups."
                } else {
                    "No matching groups."
                }));
            });
        } else {
            let mut list = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(height);
            if scroll && let Some(index) = *row {
                list = list.vertical_scroll_offset(layout::centered_row_offset(
                    index,
                    matches.len(),
                    height,
                    ui.spacing().item_spacing.y,
                ));
            }
            list.show_rows(ui, theme::FIELD_HEIGHT, matches.len(), |ui, range| {
                for index in range {
                    let (name, count) = matches[index];
                    let selected = Some(index) == *row;
                    let unit = if count == 1 { "page" } else { "pages" };
                    let item = egui::Button::new(name)
                        .frame_when_inactive(selected)
                        .selected(selected)
                        .shortcut_text(format!("{count} {unit}"))
                        .truncate();
                    let response = ui
                        .add_sized([ui.available_width(), theme::FIELD_HEIGHT], item)
                        .on_hover_text(name);
                    if response.clicked() {
                        self.chosen = Some(name.to_owned());
                        *row = Some(index);
                    }
                    submit |= response.double_clicked();
                }
            });
        }
        submit
    }
}
