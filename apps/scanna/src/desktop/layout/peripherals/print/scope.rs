use crate::desktop::{Workspace, theme, workspace::PrintScope};
use eframe::egui::{self, Key, Modifiers};

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui) -> usize {
    let count = workspace.document.pages().len();
    let marked = workspace.edits.marked.len();
    let groups = workspace.document.group_counts();
    let printer = &mut workspace.printer;
    let previous = printer.scope;
    let shortcut = if ui.is_enabled() && !ui.ctx().any_popup_open() {
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::ALT, Key::R) {
                Some(PrintScope::Range)
            } else if input.consume_key(Modifiers::ALT, Key::G) && !groups.is_empty() {
                Some(PrintScope::Group)
            } else {
                None
            }
        })
    } else {
        None
    };
    if let Some(scope) = shortcut {
        printer.scope = scope;
    }
    let scope = &mut printer.scope;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = super::defaults::SCOPE_PADDING;
        ui.label(theme::emphasis("Pages"));
        ui.selectable_value(scope, PrintScope::All, format!("All ({count})"));
        ui.add_enabled_ui(marked > 0, |ui| {
            ui.selectable_value(
                scope,
                PrintScope::Selection,
                format!("Selection ({marked})"),
            );
        })
        .response
        .on_disabled_hover_text("Mark pages in the main window.");
        ui.selectable_value(scope, PrintScope::Current, "Current page");
        ui.selectable_value(scope, PrintScope::Range, "Range")
            .on_hover_text("Enter a page list  ·  Alt+R");
        ui.add_enabled_ui(!groups.is_empty(), |ui| {
            ui.selectable_value(scope, PrintScope::Group, "Group")
                .on_hover_text("Choose a group  ·  Alt+G");
        })
        .response
        .on_disabled_hover_text("Group pages in the main window first.");
    });

    let focus = previous != *scope || shortcut.is_some();
    match *scope {
        PrintScope::Range => {
            ui.horizontal(|ui| {
                let label = ui.label(theme::emphasis("Page numbers"));
                let field = ui
                    .add_sized(
                        [ui.available_width(), theme::FIELD_HEIGHT],
                        theme::field(&mut printer.range)
                            .hint_text("1, 3-5")
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                if focus {
                    field.request_focus();
                }
            });
        }
        PrintScope::Group => {
            if printer.group.is_none() {
                printer.group = workspace
                    .document
                    .page()
                    .and_then(scanna::Page::group)
                    .or_else(|| groups.first().map(|&(name, _)| name))
                    .map(str::to_owned);
            }
            group_field(ui, &groups, &mut printer.group, focus);
        }
        _ => {}
    }
    match workspace.printer.scope.review(workspace) {
        Ok(count) => count,
        Err(message) => {
            if workspace.printer.scope == PrintScope::Range
                && workspace.printer.range.trim().is_empty()
            {
                ui.label(theme::muted(
                    "Separate page numbers and ranges with commas.",
                ));
            } else {
                ui.colored_label(theme::palette(ui.ctx()).error, message);
            }
            0
        }
    }
}

fn group_field(
    ui: &mut egui::Ui,
    groups: &[(&str, usize)],
    selected: &mut Option<String>,
    focus: bool,
) {
    ui.horizontal(|ui| {
        let prompt = ui.label(theme::emphasis("Group name"));
        let name = selected.as_deref().unwrap_or("Choose a group").to_owned();
        let width = ui.available_width();
        let field = egui::ComboBox::from_id_salt("print-group")
            .width(width)
            .selected_text(&name)
            .truncate()
            .show_ui(ui, |ui| {
                ui.set_max_width(width);
                for &(entry, count) in groups {
                    let unit = if count == 1 { "page" } else { "pages" };
                    let label = format!("{entry}  ·  {count} {unit}");
                    if ui
                        .add(
                            egui::Button::selectable(selected.as_deref() == Some(entry), &label)
                                .truncate(),
                        )
                        .on_hover_text(&label)
                        .clicked()
                    {
                        *selected = Some(entry.to_owned());
                    }
                }
            })
            .response
            .labelled_by(prompt.id)
            .on_hover_text(&name);
        if focus {
            field.request_focus();
        }
        if field.has_focus() && !groups.is_empty() && !ui.ctx().any_popup_open() {
            let up = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp));
            let down = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown));
            if up || down {
                // Keep arrow navigation in the closed list while Tab still leaves the field.
                ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                let current = groups
                    .iter()
                    .position(|&(entry, _)| Some(entry) == selected.as_deref());
                let last = groups.len() - 1;
                let next = if down {
                    current.map_or(0, |i| (i + 1).min(last))
                } else {
                    current.map_or(last, |i| i.saturating_sub(1))
                };
                *selected = Some(groups[next].0.to_owned());
            }
        }
    });
}
