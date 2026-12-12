use super::defaults::{SELECTION_SIZE, SELECTION_WINDOW};
use crate::desktop::{Workspace, layout, theme, workspace::Status};
use eframe::egui::{self, Key, Modifiers};
use scanna::{PageSelection, PageSelectionError, SheetSide};

#[cfg(test)]
mod tests;

impl Workspace {
    pub(in crate::desktop::layout) fn open_page_selection(&mut self, ctx: &egui::Context) {
        if self.edits.page_list.is_some() {
            layout::focus(ctx, SELECTION_WINDOW);
        } else {
            self.edits.page_side = None;
            self.edits.page_list = Some(String::new());
        }
    }
}

pub(in crate::desktop::layout) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(mut value) = workspace.edits.page_list.take() else {
        return;
    };
    let mut done = false;
    let close = layout::auxiliary(parent, SELECTION_WINDOW, SELECTION_SIZE, |ui| {
        done = content(workspace, ui, &mut value);
    });
    if !close && !done {
        workspace.edits.page_list = Some(value);
    } else {
        workspace.edits.page_side = None;
    }
}

fn choose_side(ui: &mut egui::Ui, side: &mut Option<SheetSide>, field: &egui::Response) {
    let choices = [
        (None, "All", Key::A),
        (Some(SheetSide::Front), "Fronts", Key::F),
        (Some(SheetSide::Back), "Backs", Key::B),
    ];
    theme::action_row(ui, |ui| {
        ui.spacing_mut().icon_spacing = theme::ITEM_SPACE;
        ui.label(theme::emphasis("Sides"));
        let controls = choices.map(|(value, label, key)| {
            if ui.input_mut(|input| input.consume_key(Modifiers::ALT, key)) {
                *side = value;
                field.request_focus();
            }
            ui.add_space(f32::from(theme::PADDING));
            ui.radio_value(side, value, label).on_hover_text(
                ui.ctx()
                    .format_shortcut(&egui::KeyboardShortcut::new(Modifiers::ALT, key)),
            )
        });
        let Some(current) = controls.iter().position(egui::Response::has_focus) else {
            return;
        };
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                controls[current].id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        let next = ui.input_mut(|input| {
            let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
            if pressed(Key::ArrowLeft) || pressed(Key::ArrowUp) {
                Some((current + choices.len() - 1) % choices.len())
            } else if pressed(Key::ArrowRight) || pressed(Key::ArrowDown) {
                Some((current + 1) % choices.len())
            } else {
                None
            }
        });
        if let Some(index) = next {
            *side = choices[index].0;
            controls[index].request_focus();
        }
    });
}

fn selection_label(count: usize, side: Option<SheetSide>) -> String {
    let noun = match side {
        Some(SheetSide::Front) => "front",
        Some(SheetSide::Back) => "back",
        None => "page",
    };
    Status::quantity(count, noun)
}

fn side_preview(
    ui: &mut egui::Ui,
    pages: &[scanna::Page],
    choice: &PageSelection,
    side: SheetSide,
    pair: bool,
) {
    let Ok(count) = choice.count(pages) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label(theme::emphasis(selection_label(count, Some(side))));
        ui.add_space(theme::SECTION_SPACE);
        let unit = if count == 1 { "Page" } else { "Pages" };
        let numbers = format!("{unit} {choice}");
        ui.add(egui::Label::new(theme::muted(&numbers)).truncate())
            .on_hover_text(numbers);
    });
    ui.label(theme::muted(if pair {
        "This records sides in page order, starting with a front."
    } else {
        "Only pages with a recorded side are included."
    }));
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, value: &mut String) -> bool {
    let pages = workspace.document.pages();
    let count = pages.len();
    let field = page_field(ui, value, count, workspace.edits.page_side.is_some());
    let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if ui.ctx().memory(|memory| memory.focused().is_none()) {
        field.request_focus();
    }
    let empty = value.trim().is_empty();
    let list = if count == 0 {
        Err(PageSelectionError::EmptyDocument)
    } else if empty {
        PageSelection::all(pages)
    } else {
        value.parse::<PageSelection>()
    };
    let scope = list.as_ref().map_err(|error| *error);
    let valid = scope.and_then(|choice| choice.count(pages));
    match valid {
        Err(error) => {
            ui.colored_label(theme::palette(ui.ctx()).error, error.to_string());
        }
        Ok(_) if empty && workspace.edits.page_side.is_some() => {
            ui.label(theme::muted("Enter page numbers to narrow the selection."));
        }
        Ok(_) => {
            ui.label(theme::muted(
                "Separate page numbers and ranges with commas.",
            ));
        }
    }
    theme::separate_sections(ui);
    choose_side(ui, &mut workspace.edits.page_side, &field);
    let side = workspace.edits.page_side;
    let active = !empty || side.is_some();
    let matches = match (scope, side) {
        (Ok(choice), Some(side)) => choice.for_side(pages, side),
        (Ok(choice), None) => valid.map(|_| Some(choice.clone())),
        (Err(error), _) => Err(error),
    };
    let ready = active && workspace.worker.is_none() && matches!(matches, Ok(Some(_)));
    let pair =
        side.is_some() && scope.is_ok_and(|choice| choice.has_recorded_sides(pages) == Ok(false));
    if !active && valid.is_ok() {
        ui.label(theme::muted(
            "Leave numbers empty to select all fronts or all backs.",
        ));
    } else if let Ok(selection) = &matches {
        match (selection, side) {
            (Some(choice), Some(side)) => side_preview(ui, pages, choice, side, pair),
            (None, _) => {
                ui.colored_label(
                    theme::palette(ui.ctx()).error,
                    "No matching sides in this selection.",
                );
            }
            (Some(_), None) => {
                if let Ok(n) = valid {
                    if n == 1 {
                        ui.label("1 page in the selection");
                    } else {
                        ui.label(format!("{n} pages in document order"));
                    }
                }
            }
        }
    }
    let action = if pair { "Pair and select" } else { "Select" };
    let mut cancel = false;
    let mut apply = enter;
    ui.add_space((ui.available_height() - theme::CONTROL_HEIGHT).max(0.));
    theme::action_row(ui, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            apply |= ui.add_enabled(ready, theme::primary(ui, action)).clicked();
            cancel = ui.add(theme::quiet("Cancel")).clicked();
        });
    });
    if cancel || !ready || !apply {
        return cancel;
    }
    if let Ok(Some(choice)) = matches
        && let Ok(indices) = choice.indices(pages)
    {
        let indices = indices.collect();
        if pair && !scope.is_ok_and(|source| workspace.pair_sides(source)) {
            return false;
        }
        workspace.select_indices(indices, ui.ctx());
        let selected = selection_label(workspace.edits.marked.len(), side);
        if workspace.status.details.is_empty() {
            workspace.status = Status::message(if pair {
                format!("Recorded sheet sides. Selected {selected}.")
            } else {
                format!("Selected {selected}.")
            });
        }
        return true;
    }
    false
}

fn page_field(ui: &mut egui::Ui, value: &mut String, count: usize, filter: bool) -> egui::Response {
    let label = ui
        .horizontal(|ui| {
            let prompt = ui.label(theme::emphasis("Page numbers"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let unit = if count == 1 { "page" } else { "pages" };
                ui.label(theme::muted(format!("{count} {unit}")));
            });
            prompt.id
        })
        .inner;
    ui.add_sized(
        [ui.available_width(), theme::FIELD_HEIGHT],
        theme::field(value)
            .hint_text(match count {
                0 => "",
                _ if filter => "All pages",
                1 => "1",
                2 => "1-2",
                3 => "1, 3",
                4 => "1, 3-4",
                _ => "1, 3-5",
            })
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label)
}
