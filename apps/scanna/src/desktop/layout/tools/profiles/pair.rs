//! Keep two related numeric settings aligned and confirm the pair on focus loss.

use crate::desktop::theme;
use eframe::egui;

pub(super) fn edit(
    ui: &mut egui::Ui,
    fields: [(&str, &mut String, &str); 2],
    focus: bool,
) -> (bool, [egui::Response; 2]) {
    let [first, second] = fields;
    let row = theme::action_row(ui, |ui| {
        let start = field(ui, first);
        if focus {
            start.request_focus();
        }
        ui.add_space(theme::SECTION_SPACE);
        let end = field(ui, second);
        // A focus transfer can outlive the frame. Never commit the first keystroke
        // typed in the other field.
        let confirm =
            (start.lost_focus() && !end.changed()) || (end.lost_focus() && !start.changed());
        (confirm, [start, end])
    });
    let (confirm, fields) = row.inner;
    if focus || fields.iter().any(egui::Response::gained_focus) {
        row.response.scroll_to_me(Some(egui::Align::Center));
    }
    (confirm && ui.is_enabled(), fields)
}

fn field(ui: &mut egui::Ui, (label, draft, help): (&str, &mut String, &str)) -> egui::Response {
    let caption = ui.label(label);
    ui.add(
        theme::field(draft)
            .id_salt(label)
            .desired_width(super::LIMIT_WIDTH),
    )
    .labelled_by(caption.id)
    .on_hover_text(help)
}

pub(super) fn guidance(
    error: std::num::ParseIntError,
    field: &str,
    maximum: impl std::fmt::Display,
) -> String {
    use std::num::IntErrorKind;
    match error.kind() {
        IntErrorKind::PosOverflow => format!("{field} cannot exceed {maximum}."),
        IntErrorKind::Empty => format!("Enter a value for {field}."),
        IntErrorKind::Zero => format!("{field} must be greater than zero."),
        _ => format!("Use a whole number for {field}."),
    }
}
