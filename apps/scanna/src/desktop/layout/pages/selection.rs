use super::defaults::{SELECTION_SIZE, SELECTION_WINDOW};
use crate::desktop::{Workspace, layout, theme};
use eframe::egui;
use scanna::{PageSelection, PageSelectionError};

#[cfg(test)]
mod tests;

impl Workspace {
    pub(in crate::desktop::layout) fn open_page_selection(&mut self, ctx: &egui::Context) {
        if self.edits.page_list.is_some() {
            layout::focus(ctx, SELECTION_WINDOW);
        } else {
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
    }
}

fn content(workspace: &mut Workspace, ui: &mut egui::Ui, value: &mut String) -> bool {
    let pages = workspace.document.pages();
    let count = pages.len();
    let enter = page_field(ui, value, count);
    let list = value.parse::<PageSelection>();
    let result = if count == 0 {
        Err(PageSelectionError::EmptyDocument)
    } else {
        list.as_ref()
            .map_err(|error| *error)
            .and_then(|choice| choice.indices(pages))
            .map(Iterator::count)
    };
    let ready = workspace.worker.is_none() && result.is_ok();
    if count > 0 && value.trim().is_empty() {
        ui.label(theme::muted(
            "Separate page numbers and ranges with commas.",
        ));
    } else {
        match result {
            Ok(1) => ui.label("1 page in the selection"),
            Ok(n) => ui.label(format!("{n} pages in document order")),
            Err(error) => ui.colored_label(theme::palette(ui.ctx()).error, error.to_string()),
        };
    }
    let mut cancel = false;
    let mut apply = enter;
    ui.add_space((ui.available_height() - theme::CONTROL_HEIGHT).max(0.));
    theme::action_row(ui, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            apply |= ui
                .add_enabled(ready, theme::primary(ui, "Select"))
                .clicked();
            cancel = ui.add(theme::quiet("Cancel")).clicked();
        });
    });
    if cancel || !ready || !apply {
        return cancel;
    }
    if let Ok(choice) = list
        && let Ok(indices) = choice.indices(pages)
    {
        workspace.select_indices(indices.collect(), ui.ctx());
        return true;
    }
    false
}

fn page_field(ui: &mut egui::Ui, value: &mut String, count: usize) -> bool {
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
    let field = ui
        .add_sized(
            [ui.available_width(), theme::FIELD_HEIGHT],
            theme::field(value)
                .hint_text(match count {
                    0 => "",
                    1 => "1",
                    2 => "1-2",
                    3 => "1, 3",
                    4 => "1, 3-4",
                    _ => "1, 3-5",
                })
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label);
    let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    if ui.ctx().memory(|memory| memory.focused().is_none()) {
        field.request_focus();
    }
    enter
}
