//! Keep a page limit edit local until the operator confirms a valid value.

use crate::desktop::theme;
use eframe::egui;
use scanna::SanePageLimit;

pub(super) fn settings(ui: &mut egui::Ui, draft: &mut Option<String>, focus: bool) {
    theme::separate_sections(ui);
    // Keep the new field off the edge when the compact device list first opens.
    let scrolls = ui.ctx().input(|input| input.content_rect().height()) < super::WINDOW_SIZE[1];
    if scrolls {
        ui.add_space(f32::from(theme::PADDING));
    }
    let active = SanePageLimit::current();
    let value = draft.get_or_insert_with(|| active.mebibytes.to_string());
    if let Some(limit) = show(ui, value, active, focus) {
        limit.apply();
    }
}

pub(super) fn limit(draft: &str) -> Option<SanePageLimit> {
    Some(SanePageLimit {
        mebibytes: draft.trim().parse().ok()?,
    })
}

pub(super) fn show(
    ui: &mut egui::Ui,
    draft: &mut String,
    active: SanePageLimit,
    focus: bool,
) -> Option<SanePageLimit> {
    let row = theme::action_row(ui, |ui| {
        let caption = ui.label(theme::emphasis("SANE limit per side (MiB)"));
        let field = ui
            .add(
                theme::field(draft)
                    .id_salt("sane-page-mib")
                    .desired_width(super::LIMIT_WIDTH),
            )
            .labelled_by(caption.id)
            .on_hover_text("Limit both the incoming data and the unpacked image for each side.");
        super::hint(ui, egui::Key::M);
        if focus {
            field.request_focus();
        }
        field
    });
    let field = row.inner;
    if focus || field.gained_focus() {
        row.response.scroll_to_me(Some(egui::Align::Center));
    }
    let Some(value) = limit(draft) else {
        ui.horizontal(|ui| {
            ui.colored_label(
                theme::palette(ui.ctx()).error,
                "Use whole MiB above zero. Limit unchanged.",
            );
            if ui.link("Revert").clicked() {
                *draft = active.mebibytes.to_string();
                field.request_focus();
            }
        });
        return None;
    };
    let changed = value != active;
    let commit = changed && field.lost_focus() && ui.is_enabled();
    ui.horizontal(|ui| {
        ui.label(theme::muted(if changed && !commit {
            "Press Enter or leave the field to apply for this session."
        } else {
            "This session only. Input and decoded pixels must each fit."
        }));
    });
    commit.then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::layout::{MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH};
    use egui::{Key, Modifiers};
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn invalid_input_can_be_restored_and_a_valid_limit_needs_confirmation() {
        let start = SanePageLimit::DEFAULT;
        let mut view = Harness::builder()
            .with_size([MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT])
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, (draft, limit, enabled)| {
                    ui.add_enabled_ui(*enabled, |ui| {
                        if let Some(new) = show(ui, draft, *limit, false) {
                            *limit = new;
                        }
                    });
                },
                (start.mebibytes.to_string(), start, true),
            );
        view.run();
        let label = "SANE limit per side (MiB)";
        for value in ["0", "1.5", "4294967296", "768"] {
            view.get_by_label(label).click();
            view.run();
            view.key_press_modifiers(Modifiers::COMMAND, Key::A);
            view.run();
            view.get_by_label(label).type_text(value);
            view.run();
            assert_eq!(view.state().1, start);
            view.key_press(Key::Enter);
            view.run();
            if value != "768" {
                assert_eq!(view.state().1, start);
                view.get_by_label_contains("Limit unchanged");
                view.get_by_label("Revert").click();
                view.run();
                assert_eq!(view.state().0, start.mebibytes.to_string());
                assert!(view.get_by_label(label).is_focused());
            }
        }
        assert_eq!(view.state().1.mebibytes.get(), 768);
        view.state_mut().2 = false;
        view.run();
        view.get_by_label(label).click();
        view.run();
        assert!(!view.get_by_label(label).is_focused());
    }
}
