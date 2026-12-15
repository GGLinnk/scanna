//! Edit session limits together, keeping invalid drafts away from the scanner.

use crate::desktop::{theme, workspace::TimeoutFields};
use eframe::egui;
use scanna::AirScanTimeouts;

pub(super) fn show(
    ui: &mut egui::Ui,
    fields: &mut TimeoutFields,
    active: AirScanTimeouts,
    focus: bool,
) -> Option<AirScanTimeouts> {
    ui.horizontal(|ui| {
        ui.label(theme::emphasis("AirScan timeouts"));
        let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::ALT, egui::Key::W);
        ui.label(theme::muted(ui.ctx().format_shortcut(&shortcut)));
    });
    let row = theme::action_row(ui, |ui| {
        let response = seconds(ui, "Response (s)", &mut fields.headers)
            .on_hover_text("Wait for the scanner to start sending data (Alt+W)");
        if focus {
            response.request_focus();
        }
        ui.add_space(theme::SECTION_SPACE);
        let page = seconds(ui, "Full page (s)", &mut fields.page)
            .on_hover_text("Receive the entire page, including the initial wait and retries");
        // egui remembers a focus transfer for another frame.
        // Do not commit the first keystroke typed into the next field.
        (response.lost_focus() && !page.changed()) || (page.lost_focus() && !response.changed())
    });
    if focus {
        row.response.scroll_to_me(Some(egui::Align::Center));
    }
    let Some(limits) = fields.limits() else {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                theme::palette(ui.ctx()).error,
                "Use positive whole seconds. Limits unchanged.",
            );
            if ui.link("Revert").clicked() {
                *fields = active.into();
            }
        });
        return None;
    };
    let changed = limits != active;
    let commit = changed && row.inner && ui.is_enabled();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(if changed && !commit {
            "Press Enter or leave the field to apply for this session."
        } else {
            "This session only. Full page time includes retries."
        }));
    });
    commit.then_some(limits)
}

fn seconds(ui: &mut egui::Ui, label: &str, draft: &mut String) -> egui::Response {
    let caption = ui.label(label);
    ui.add(
        theme::field(draft)
            .id_salt(label)
            .desired_width(super::TIMEOUT_WIDTH),
    )
    .labelled_by(caption.id)
}
