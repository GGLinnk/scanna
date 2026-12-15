//! Browse the actual destination of each committed file, including partial exports.

use crate::desktop::{
    layout::{
        alt_shortcut, centered_row_offset,
        defaults::{FILE_REPORT_ROWS, REPORT_FOLDER_SHARE},
    },
    theme,
};
use eframe::egui::{self, Key, Modifiers, Ui};
use std::path::{Path, PathBuf};

pub(super) fn path_label(ui: &mut Ui, path: &Path) {
    ui.add(
        egui::Label::new(path.display().to_string())
            .selectable(true)
            .wrap(),
    );
}

fn navigate(ui: &Ui, selected: &mut usize, last: usize) -> bool {
    *selected = (*selected).min(last);
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::Home) {
            *selected = 0;
        } else if input.consume_key(Modifiers::NONE, Key::End) {
            *selected = last;
        } else if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
            *selected = selected.saturating_sub(1);
        } else if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
            *selected = (*selected + 1).min(last);
        } else {
            return false;
        }
        true
    })
}

fn rows(ui: &mut Ui, files: &[PathBuf], selected: &mut usize, scroll: bool) {
    let stride = theme::FIELD_HEIGHT + ui.spacing().item_spacing.y;
    let height = FILE_REPORT_ROWS * stride - ui.spacing().item_spacing.y;
    let mut list = egui::ScrollArea::vertical()
        .id_salt("saved-files")
        .auto_shrink([false, true])
        .max_height(height);
    if scroll {
        list = list.vertical_scroll_offset(centered_row_offset(
            *selected,
            files.len(),
            height,
            ui.spacing().item_spacing.y,
        ));
    }
    list.show_rows(ui, theme::FIELD_HEIGHT, files.len(), |ui, range| {
        for index in range {
            let path = &files[index];
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let folder = path
                .parent()
                .and_then(Path::file_name)
                .unwrap_or_default()
                .to_string_lossy();
            // The button truncates its first label. Bound the other column independently.
            let folder = egui::WidgetText::from(folder.as_ref()).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                ui.available_width() * REPORT_FOLDER_SHARE,
                egui::TextStyle::Button,
            );
            let active = index == *selected;
            let item = egui::Button::selectable(active, name.as_ref())
                .right_text(egui::WidgetText::Galley(folder))
                .truncate();
            let response = ui
                .add_sized([ui.available_width(), theme::FIELD_HEIGHT], item)
                .on_hover_ui(|ui| path_label(ui, path));
            if active && scroll {
                response.request_focus();
            }
            if response.clicked() {
                *selected = index;
            }
        }
    });
}

pub(super) fn during_capture(ui: &mut Ui, files: &[PathBuf], selected: &mut usize) {
    egui::ScrollArea::vertical()
        .id_salt("capture-copies")
        .show(ui, |ui| {
            ui.heading("Page copies");
            ui.label(theme::muted(
                "Scanning continues. These images are unencrypted.",
            ));
            theme::separate_sections(ui);
            if files.is_empty() {
                ui.label("Waiting for the first image to be saved.");
            } else {
                show(ui, files, selected);
            }
        });
}

pub(super) fn show(ui: &mut Ui, files: &[PathBuf], selected: &mut usize) {
    let scroll = navigate(ui, selected, files.len() - 1);
    if files.len() > 1 {
        ui.horizontal(|ui| {
            ui.label(theme::emphasis("Saved files"));
            ui.label(theme::muted(format!(
                "{} of {}",
                *selected + 1,
                files.len()
            )));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(ui.spacing().button_padding.x);
                ui.label(theme::muted("Folder"));
            });
        });
        rows(ui, files, selected, scroll);
        theme::separate_sections(ui);
    } else {
        ui.label(theme::emphasis("Saved file"));
    }
    path_label(ui, &files[*selected]);
    theme::action_row(ui, |ui| {
        let copy = ui
            .link(theme::caption(ui, "Copy path", Key::P))
            .on_hover_text("Copy the selected path");
        if copy.clicked() || alt_shortcut(ui, Key::P) {
            ui.ctx().copy_text(files[*selected].display().to_string());
        }
        if files.len() > 1 {
            ui.add_space(theme::SECTION_SPACE);
            let all = ui
                .link(theme::caption(ui, "Copy all paths", Key::C))
                .on_hover_text("Copy one saved path per line");
            if all.clicked() || alt_shortcut(ui, Key::C) {
                let paths = files
                    .iter()
                    .map(|path| path.to_string_lossy())
                    .collect::<Vec<_>>();
                ui.ctx().copy_text(paths.join("\n"));
            }
        }
    });
}
