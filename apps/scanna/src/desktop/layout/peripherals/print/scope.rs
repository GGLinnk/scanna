use crate::desktop::{Workspace, theme, workspace::PrintScope};
use eframe::egui::{self, Key, Modifiers};

pub(super) fn take_shortcut(ui: &egui::Ui) -> Option<PrintScope> {
    ui.input_mut(|input| {
        super::defaults::SCOPES
            .into_iter()
            .find_map(|(key, scope)| input.consume_key(Modifiers::ALT, key).then_some(scope))
    })
}

pub(super) fn draw(
    workspace: &mut Workspace,
    ui: &mut egui::Ui,
    shortcut: Option<PrintScope>,
) -> usize {
    let count = workspace.document.pages().len();
    let marked = workspace.edits.marked.len();
    let groups = workspace.document.group_counts();
    let printer = &mut workspace.printer;
    let previous = printer.scope;
    if let Some(scope) = shortcut {
        printer.scope = scope;
    }
    let scope = &mut printer.scope;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = super::defaults::SCOPE_PADDING;
        let wide = ui.available_width() >= super::defaults::SETTINGS_WIDTH;
        ui.label(theme::emphasis("Pages"));
        if wide {
            ui.add_space(theme::ITEM_SPACE);
        }
        ui.selectable_value(
            scope,
            PrintScope::All,
            theme::cue(ui, &format!("All ({count})"), Key::A),
        )
        .on_hover_text("Print all pages");
        ui.add_enabled_ui(marked > 0, |ui| {
            ui.selectable_value(
                scope,
                PrintScope::Selection,
                theme::cue(ui, &format!("Selection ({marked})"), Key::S),
            )
            .on_hover_text("Print marked pages");
        })
        .response
        .on_disabled_hover_text("Mark pages in the main window.");
        ui.selectable_value(
            scope,
            PrintScope::Current,
            theme::cue(ui, "Current page", Key::C),
        )
        .on_hover_text("Print the current page");
        ui.selectable_value(scope, PrintScope::Range, theme::cue(ui, "Range", Key::R))
            .on_hover_text("Enter a page list");
        ui.add_enabled_ui(!groups.is_empty(), |ui| {
            ui.selectable_value(scope, PrintScope::Group, theme::cue(ui, "Group", Key::G))
                .on_hover_text("Choose a group");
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
                            .id_salt("page-range")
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
        PrintScope::Selection | PrintScope::Current => {
            if let Ok(selection) = workspace.printer.scope.resolve(workspace) {
                let numbers = selection.to_string();
                let label = if workspace.printer.scope == PrintScope::Current {
                    "Source page"
                } else {
                    "Marked pages"
                };
                ui.horizontal(|ui| {
                    ui.label(theme::emphasis(label));
                    ui.add(egui::Label::new(theme::muted(&numbers)).truncate())
                        .on_hover_text(numbers);
                });
            }
        }
        _ => {}
    }
    let review = workspace.printer.scope.review(workspace);
    if matches!(
        workspace.printer.scope,
        PrintScope::Range | PrintScope::Group
    ) {
        let empty = workspace.printer.scope == PrintScope::Range
            && workspace.printer.range.trim().is_empty();
        let hint = if empty {
            "Separate page numbers and ranges with commas."
        } else {
            ""
        };
        let message = review.as_ref().err().filter(|_| !empty).map(String::as_str);
        theme::feedback(ui, hint, message);
    } else if let Err(message) = &review {
        theme::feedback(ui, "", Some(message));
    }
    review.unwrap_or_default()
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
                theme::menu_list(ui);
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
        if field.has_focus() && !groups.is_empty() && !crate::desktop::layout::popup_open(ui.ctx())
        {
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
