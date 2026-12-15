use super::*;
use crate::desktop::theme;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn a_focused_field_and_its_tooltip_do_not_repeat_the_same_live_message() {
    use egui::accesskit::{Invalid, Live, Role};
    use egui_kittest::kittest::NodeT;

    const ISSUE: &str = "Use 1 to 12 digits for the counter.";
    let mut view = Harness::builder()
        .with_size([420., 220.])
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, value: &mut String| {
                let label = ui.label("Filename template");
                let field = ui.text_edit_singleline(value).labelled_by(label.id);
                field_issue(ui, &field, Some(ISSUE));
            },
            String::from("{counter:13}"),
        );
    view.run();
    let field = view.get_by_role_and_label(Role::TextInput, "Filename template");
    assert_eq!(field.accesskit_node().data().invalid(), Some(Invalid::True));
    assert_eq!(field.accesskit_node().data().description(), Some(ISSUE));
    assert_eq!(
        view.get_by_role_and_label(Role::Button, ISSUE)
            .accesskit_node()
            .data()
            .live(),
        Some(Live::Polite)
    );
    field.focus();
    view.run();
    let target = view.get_by_role_and_label(Role::Button, ISSUE);
    assert_eq!(target.accesskit_node().data().live(), Some(Live::Off));
    target.focus();
    view.run_steps(4);
    assert!(view.get_by_role_and_label(Role::Button, ISSUE).is_focused());
    let bubble = view.get_by_role_and_label(Role::Tooltip, ISSUE);
    assert_eq!(bubble.accesskit_node().data().live(), Some(Live::Off));
}

fn painted(frame: &egui::FullOutput, text: &str) -> Option<egui::Rect> {
    frame
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(glyphs) if glyphs.galley.text() == text => {
                Some(glyphs.visual_bounding_rect())
            }
            _ => None,
        })
}

#[test]
fn the_explanation_is_reachable_without_moving_or_covering_the_next_field() {
    const ISSUE: &str = "Pixels must be greater than zero.";
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut view = Harness::builder()
                .with_size([460., 240.])
                .with_pixels_per_point(scale)
                .with_context_setup(theme::configure)
                .build_ui_state(
                    |ui, invalid: &mut bool| {
                        ui.label("Input bytes");
                        feedback(ui, "Per side", invalid.then_some(ISSUE));
                        ui.label("Next field");
                    },
                    false,
                );
            view.ctx.set_theme(appearance);
            view.run();
            let next = painted(view.output(), "Next field").unwrap();
            *view.state_mut() = true;
            view.run();
            assert!(painted(view.output(), ISSUE).is_none());
            assert_eq!(painted(view.output(), "Next field"), Some(next));
            view.get_by_label(ISSUE).hover();
            view.run_steps(4);
            let text = painted(view.output(), ISSUE).expect("hover must reveal the full message");
            view.hover_at(text.center());
            view.run_steps(3);
            assert_eq!(painted(view.output(), ISSUE), Some(text));
            view.hover_at(egui::pos2(430., 215.));
            view.run_steps(3);
            assert!(painted(view.output(), ISSUE).is_none());
            view.get_by_label(ISSUE).focus();
            view.run_steps(4);
            assert!(painted(view.output(), ISSUE).is_some());
            *view.state_mut() = false;
            view.run_steps(3);
            assert!(painted(view.output(), ISSUE).is_none());
            assert_eq!(painted(view.output(), "Next field"), Some(next));
        }
    }
}

#[test]
fn escape_hides_only_the_explanation_until_the_target_is_activated_again() {
    const ISSUE: &str = "Check the last sheet.";
    for keyboard in [false, true] {
        let mut view = Harness::builder()
            .with_size([460., 240.])
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, dismissed: &mut usize| {
                    if dismiss_info(ui.ctx()) {
                        *dismissed += 1;
                    }
                    info(ui, Some(ISSUE));
                    ui.label("Next field");
                },
                0,
            );
        if keyboard {
            view.get_by_label(ISSUE).focus();
        } else {
            view.get_by_label(ISSUE).hover();
        }
        view.run_steps(4);
        let text = painted(view.output(), ISSUE).expect("Explanation hidden");
        let next = painted(view.output(), "Next field");
        view.key_press(egui::Key::Escape);
        view.run_steps(4);
        assert_eq!(*view.state(), 1);
        assert!(painted(view.output(), ISSUE).is_none());
        assert_eq!(painted(view.output(), "Next field"), next);
        if keyboard {
            assert!(view.get_by_label(ISSUE).is_focused());
            view.key_press(egui::Key::Enter);
        } else {
            view.hover_at(egui::pos2(430., 215.));
            view.run_steps(3);
            view.get_by_label(ISSUE).hover();
        }
        view.run_steps(4);
        assert_eq!(painted(view.output(), ISSUE), Some(text));
        view.key_press(egui::Key::Escape);
        view.run_steps(4);
        view.key_press(egui::Key::Escape);
        view.run_steps(3);
        assert_eq!(*view.state(), 2);
    }
}

#[test]
fn menu_access_letters_leave_every_glyph_in_place() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            theme::configure(&ctx);
            ctx.set_theme(appearance);
            let mut input = egui::RawInput::default();
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let frame = ctx.run_ui(input, |ui| {
                for (title, key) in [
                    ("Rotate right", egui::Key::R),
                    ("Rotate 180°", egui::Key::O),
                    ("Move earlier", egui::Key::E),
                    ("Move pages…", egui::Key::P),
                    ("Rescan page", egui::Key::S),
                ] {
                    let positions = |visible| {
                        let job = theme::mnemonic(ui, title, key, visible);
                        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                        galley.rows[0]
                            .glyphs
                            .iter()
                            .map(|glyph| glyph.pos)
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(positions(false), positions(true), "{title} at {scale}");
                }
            });
            frame.drop_without_applying_deltas();
        }
    }
}

#[test]
fn alt_changes_only_the_underline_of_the_assigned_letter() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        theme::configure(&ctx);
        ctx.set_theme(appearance);
        let mut start = None;
        for modifiers in [
            egui::Modifiers::NONE,
            egui::Modifiers::ALT,
            egui::Modifiers::NONE,
        ] {
            let frame = ctx.run_ui(
                egui::RawInput {
                    events: vec![egui::Event::ModifiersChanged(modifiers)],
                    ..Default::default()
                },
                |ui| {
                    let job = theme::cue(ui, "Existing groups", egui::Key::G);
                    let marked: String = job
                        .sections
                        .iter()
                        .filter(|section| !section.format.underline.is_empty())
                        .map(|section| {
                            &job.text[section.byte_range.start.0..section.byte_range.end.0]
                        })
                        .collect();
                    assert_eq!(marked, if modifiers.alt { "g" } else { "" });
                    let response = ui.add(theme::quiet(job));
                    assert_eq!(*start.get_or_insert(response.rect), response.rect);
                },
            );
            assert!(painted(&frame, "Existing groups").is_some());
            frame.drop_without_applying_deltas();
        }
    }
}
