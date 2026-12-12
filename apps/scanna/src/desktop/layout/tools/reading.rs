//! Review one output page at a time without changing the saved OCR layer.

use crate::desktop::{
    Workspace, layout, theme,
    workspace::{Reading, ReadingState},
};
use eframe::egui::{self, Key, Modifiers};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Current,
    Changed,
    Empty,
}

pub(super) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(reading) = workspace.edits.reading.as_ref().filter(|item| item.visible) else {
        return;
    };
    let source = if workspace.document.page().is_none() {
        Source::Empty
    } else if reading.current(workspace) {
        Source::Current
    } else {
        Source::Changed
    };
    let idle = workspace.worker.is_none();
    let mut refresh = false;
    let Some(reading) = &mut workspace.edits.reading else {
        return;
    };
    let close = layout::auxiliary(parent, layout::READING_WINDOW, layout::READING_SIZE, |ui| {
        refresh = content(ui, reading, source, idle);
    });
    if close {
        if reading.edited || reading.state == ReadingState::Pending {
            reading.visible = false;
            if reading.state == ReadingState::Confirm {
                reading.state = ReadingState::Ready;
            }
        } else {
            workspace.edits.reading = None;
        }
    } else if refresh {
        workspace.read_selection(parent.ctx());
    }
}

fn shortcut(ui: &egui::Ui, key: Key) -> bool {
    ui.input_mut(|input| input.consume_key(Modifiers::ALT, key))
}

fn navigation(ui: &mut egui::Ui, reading: &mut Reading) {
    ui.horizontal(|ui| {
        ui.set_height(theme::FIELD_HEIGHT);
        let count = reading.text.len();
        ui.label(theme::emphasis(format!(
            "Page {} of {count}",
            reading.index + 1
        )));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if count > 1 {
                for (step, key, label, hint) in [
                    (1, Key::ArrowRight, "Next", "Next output page (Alt+Right)"),
                    (
                        -1,
                        Key::ArrowLeft,
                        "Previous",
                        "Previous output page (Alt+Left)",
                    ),
                ] {
                    if ui
                        .add_enabled(reading.can_step(step), theme::quiet(label))
                        .on_hover_text(hint)
                        .clicked()
                        || shortcut(ui, key)
                    {
                        reading.step(step);
                    }
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let name = reading.title();
                ui.add(egui::Label::new(theme::muted(&name)).truncate())
                    .on_hover_text(name);
            });
        });
    });
}

fn feedback(reading: &Reading, source: Source) -> &'static str {
    match reading.state {
        ReadingState::Confirm => "Replace your edits with a new reading?",
        ReadingState::Pending => "Reading the current pages locally…",
        ReadingState::Failed => "Reading failed. The earlier text is still available.",
        ReadingState::Ready if source == Source::Empty => {
            "The document is empty. You can still copy this text."
        }
        ReadingState::Ready if source == Source::Changed && reading.edited => {
            "Pages or settings changed. Edits are for copying only."
        }
        ReadingState::Ready if source == Source::Changed => {
            "Pages or settings changed. Press Alt+U to read again."
        }
        ReadingState::Ready if reading.edited => {
            "Edits apply to copies only. The PDF text stays unchanged."
        }
        ReadingState::Ready if reading.text[reading.index].trim().is_empty() => {
            "No text detected on this page."
        }
        ReadingState::Ready => "Select a passage to copy it. Press Alt+E to edit.",
    }
}

fn content(ui: &mut egui::Ui, reading: &mut Reading, source: Source, idle: bool) -> bool {
    if source == Source::Empty && reading.state == ReadingState::Confirm {
        reading.state = ReadingState::Ready;
    }
    let enabled = idle && source != Source::Empty;
    navigation(ui, reading);
    let height = (ui.available_height()
        - theme::CONTROL_HEIGHT
        - theme::FIELD_HEIGHT
        - 2. * ui.spacing().item_spacing.y)
        .max(theme::FIELD_HEIGHT);
    let id = reading.id.with(reading.index);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut reading.text[reading.index])
                .id(id.with("text"))
                .desired_width(f32::INFINITY)
                .desired_rows(1);
            let response = ui
                .add_enabled_ui(reading.state != ReadingState::Pending, |ui| {
                    ui.add_sized([ui.available_width(), height], edit)
                })
                .inner;
            if reading.state != ReadingState::Pending && shortcut(ui, Key::E) {
                response.request_focus();
            }
            if response.changed() {
                reading.edited = true;
                reading.state = ReadingState::Ready;
            }
        });
    ui.horizontal(|ui| {
        ui.set_height(theme::FIELD_HEIGHT);
        let hint = feedback(reading, source);
        ui.add(egui::Label::new(theme::muted(hint)).truncate())
            .on_hover_text(hint);
    });
    let mut read = false;
    ui.horizontal(|ui| {
        ui.set_height(theme::CONTROL_HEIGHT);
        if reading.state == ReadingState::Confirm {
            if ui
                .add(theme::primary(ui, "Keep edits"))
                .on_hover_text("Keep edits (Alt+K)")
                .clicked()
                || shortcut(ui, Key::K)
            {
                reading.state = ReadingState::Ready;
            } else {
                read = ui
                    .add_enabled(enabled, theme::quiet("Replace edits"))
                    .on_hover_text("Replace edits after a successful read (Alt+R)")
                    .clicked()
                    || (enabled && shortcut(ui, Key::R));
            }
            return;
        }
        let label = if reading.text.len() == 1 {
            "Copy text"
        } else {
            "Copy all"
        };
        if ui
            .add(theme::primary(ui, label))
            .on_hover_text("Copy all pages (Alt+C)")
            .clicked()
            || shortcut(ui, Key::C)
        {
            ui.ctx().copy_text(reading.text.join("\n\n"));
        }
        if reading.text.len() > 1
            && (ui
                .add(theme::quiet("Copy page"))
                .on_hover_text("Copy this page (Alt+P)")
                .clicked()
                || shortcut(ui, Key::P))
        {
            ui.ctx().copy_text(reading.text[reading.index].clone());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            read = ui
                .add_enabled(enabled, theme::quiet("Read again"))
                .on_hover_text("Read the current pages (Alt+U)")
                .clicked()
                || (enabled && shortcut(ui, Key::U));
        });
    });
    read
}
