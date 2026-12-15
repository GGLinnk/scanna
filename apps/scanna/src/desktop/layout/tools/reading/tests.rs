use super::*;
use crate::desktop::layout::tests::tool_labels;
use scanna::{OcrProvider, Page, Recognition};

fn alt_key(key: Key) -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::ALT,
        }],
        ..Default::default()
    }
}

fn blank_pair() -> Box<Reading> {
    let source = Page::from_image(image::DynamicImage::new_luma8(50, 20), "Book".into()).unwrap();
    Reading::read(
        vec![source; 2],
        Recognition {
            provider: OcrProvider::Block,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn actions_fit_the_smallest_and_default_windows_without_covering_text() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            for size in [
                [layout::MIN_TOOL_WIDTH, layout::MIN_TOOL_HEIGHT],
                layout::READING_SIZE,
            ] {
                let mut reading = blank_pair();
                for (state, source, edited) in [
                    (ReadingState::Ready, Source::Changed, false),
                    (ReadingState::Ready, Source::Current, true),
                    (ReadingState::Ready, Source::Empty, true),
                    (ReadingState::Confirm, Source::Changed, true),
                    (ReadingState::Pending, Source::Changed, true),
                    (ReadingState::Restoring, Source::Current, false),
                    (ReadingState::Failed, Source::Changed, true),
                ] {
                    reading.text[0] = if edited {
                        "Draft".into()
                    } else {
                        String::new()
                    };
                    reading.draft_changed();
                    reading.state = state;
                    let message = feedback(&reading, source).to_owned();
                    let mut draw = |ui: &mut egui::Ui| {
                        assert!(content(ui, &mut reading, source, true) == Action::None)
                    };
                    tool_labels(&context, scale, size, &mut draw);
                    let labels = tool_labels(&context, scale, size, &mut draw);
                    let actions: &[&str] = if state == ReadingState::Confirm {
                        &["Keep edits", "Replace edits"]
                    } else if source == Source::Current && edited {
                        &["Copy all", "Copy page", "Apply edits", "Update reading"]
                    } else {
                        &["Copy all", "Copy page", "Update reading"]
                    };
                    let notice = if state == ReadingState::Failed
                        || (source == Source::Current && reading.message().is_some())
                    {
                        assert!(!labels.contains_key(&message));
                        "i"
                    } else {
                        message.as_str()
                    };
                    for &key in ["Page 1 of 2", "Book", "Previous", "Next", notice]
                        .iter()
                        .chain(actions)
                    {
                        assert!(
                            labels.contains_key(key),
                            "Missing {key} at {scale} in {labels:?}"
                        );
                    }
                    for row in [&["Page 1 of 2", "Book", "Previous", "Next"][..], actions] {
                        for pair in row.windows(2) {
                            let [a, b] = [labels[pair[0]], labels[pair[1]]];
                            assert!(
                                a.right() < b.left() && (a.center().y - b.center().y).abs() <= 1.,
                                "{pair:?} {a:?} {b:?}"
                            );
                        }
                    }
                    assert!(labels[notice].bottom() < labels[actions[0]].top());
                }
            }
        }
    }
}

#[test]
fn an_empty_document_cancels_replacement_and_keeps_copying_available() {
    let ctx = egui::Context::default();
    let mut reading = blank_pair();
    reading.text[0] = "Corrected".into();
    reading.draft_changed();
    reading.state = ReadingState::Confirm;
    for key in [Key::R, Key::U, Key::P] {
        let frame = ctx.run_ui(alt_key(key), |ui| {
            assert!(content(ui, &mut reading, Source::Empty, true) == Action::None);
        });
        assert!(reading.state == ReadingState::Ready);
        assert!(feedback(&reading, Source::Empty).contains("still copy"));
        let copied =
            frame.platform_output.commands.iter().any(
                |cmd| matches!(cmd, egui::OutputCommand::CopyText(text) if text == "Corrected"),
            );
        assert_eq!(copied, key == Key::P);
        frame.drop_without_applying_deltas();
    }
}

#[test]
fn copy_shortcuts_keep_the_page_boundaries_and_use_the_corrected_text() {
    let ctx = egui::Context::default();
    let mut reading = blank_pair();
    reading.text = vec!["corrected".into(), "next".into()];
    reading.draft_changed();
    for (key, expected) in [(Key::P, "corrected"), (Key::C, "corrected\n\nnext")] {
        let frame = ctx.run_ui(alt_key(key), |ui| {
            content(ui, &mut reading, Source::Current, true);
        });
        assert!(
            frame
                .platform_output
                .commands
                .iter()
                .any(|cmd| matches!(cmd, egui::OutputCommand::CopyText(text) if text == expected))
        );
        frame.drop_without_applying_deltas();
    }
}

#[test]
fn the_problem_follows_the_page_and_selects_only_its_line_once() {
    let ctx = egui::Context::default();
    let mut reading = blank_pair();
    let before = "Été 東京\r\n";
    let line = "mot en trop";
    reading.text[1] = format!("{before}{line}\r\nsuite");
    reading.step(1);
    reading.draft_changed();
    reading.report(
        1,
        scanna::TextEditError::WordCount {
            line: 2,
            expected: 2,
        },
    );
    let editor = reading.id.with(1_usize).with("text");
    ctx.run_ui(Default::default(), |ui| {
        content(ui, &mut reading, Source::Current, true);
    })
    .drop_without_applying_deltas();
    assert!(ctx.memory(|memory| memory.has_focus(editor)));
    let range = egui::TextEdit::load_state(&ctx, editor)
        .unwrap()
        .cursor
        .char_range()
        .unwrap();
    let start = before.chars().count();
    assert_eq!(
        range.as_sorted_char_range(),
        start.into()..(start + line.chars().count()).into()
    );
    assert!(reading.take_focus().is_none());
    reading.step(-1);
    assert!(reading.message().is_none());
    assert!(!reading.can_reset_line());
    reading.text[0] = "Separate draft".to_owned();
    reading.draft_changed();
    reading.step(1);
    assert!(reading.message().unwrap().contains("Line 2."));
    assert!(reading.can_reset_line());
    reading.text[1].clear();
    reading.draft_changed();
    assert!(reading.message().is_none());
    assert!(reading.edited());
    reading.step(-1);
    reading.text[0].clear();
    reading.draft_changed();
    assert!(!reading.edited());
}

#[test]
fn spacing_guidance_and_the_reset_link_fit_together_at_every_scale() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let context = egui::Context::default();
        context.set_theme(appearance);
        theme::configure(&context);
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [
                [layout::MIN_TOOL_WIDTH, layout::MIN_TOOL_HEIGHT],
                layout::READING_SIZE,
            ] {
                let mut reading = blank_pair();
                reading.text[0] = "one too many".into();
                reading.draft_changed();
                reading.report(
                    0,
                    scanna::TextEditError::WordCount {
                        line: 1,
                        expected: 2,
                    },
                );
                let message = reading.message().unwrap().to_owned();
                let mut draw = |ui: &mut egui::Ui| {
                    assert!(content(ui, &mut reading, Source::Current, true) == Action::None);
                };
                tool_labels(&context, scale, size, &mut draw);
                let labels = tool_labels(&context, scale, size, &mut draw);
                assert!(!labels.contains_key(&message));
                let hint = labels["i"];
                let link = labels["Reset line"];
                assert!(hint.right() < link.left());
                assert!((hint.center().y - link.center().y).abs() <= 1.);
                assert!(link.bottom() < labels["Apply edits"].top());
            }
        }
    }
}

#[test]
fn the_incompatible_line_scrolls_into_view_and_a_click_resets_only_that_line() {
    // A long sheet of 5 by 7 labels keeps the error far outside the first screen.
    let glyph = [14, 17, 17, 31, 17, 17, 17];
    let pixels = image::GrayImage::from_fn(5, 800, |x, y| {
        let row = glyph.get(y as usize % 10).copied().unwrap_or_default();
        image::Luma([if row & (16 >> x) != 0 { 0 } else { 255 }])
    });
    let mut page = Page::from_image(pixels.into(), "Labels".into()).unwrap();
    let settings = Recognition {
        provider: OcrProvider::Block,
        ..Default::default()
    };
    let mut reading = Reading::read(vec![page.clone()], settings.clone()).unwrap();
    let mut review = settings.engine().unwrap().review(&page).unwrap();
    let mut lines: Vec<_> = reading.text[0].lines().collect();
    assert_eq!(lines, vec!["A"; 80]);
    lines[0] = "B";
    lines[72] = "two labels";
    let draft = lines.join("\n");
    lines[72] = "A";
    let recovered = lines.join("\n");
    let reason = review
        .apply(&mut page, scanna::AreaIndex(0), &draft)
        .unwrap_err();
    reading.text[0] = draft;
    reading.draft_changed();
    reading.report(0, reason);
    let ctx = egui::Context::default();
    theme::configure(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(460., 300.));
    let mut draw = |ui: &mut egui::Ui| {
        content(ui, &mut reading, Source::Current, true);
    };
    let mut position = None;
    for frame_index in 0..10 {
        let frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(frame_index as f64 / 10.),
                ..Default::default()
            },
            &mut draw,
        );
        if frame_index == 9 {
            let mut visible = false;
            for clipped in &frame.shapes {
                let egui::Shape::Text(text) = &clipped.shape else {
                    continue;
                };
                if text.galley.text() == "Reset line" {
                    position = Some(text.visual_bounding_rect().center());
                }
                if text.galley.text().contains("two labels") {
                    let cursor = egui::text::CCursor::new(72_usize * 2);
                    let rect = text
                        .galley
                        .pos_from_cursor(cursor)
                        .translate(text.pos.to_vec2());
                    visible = clipped.clip_rect.contains_rect(rect);
                }
            }
            assert!(visible, "The selected text is outside the scrolling editor");
        }
        frame.drop_without_applying_deltas();
    }
    let pos = position.unwrap();
    for pressed in [true, false] {
        let events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: Modifiers::NONE,
            },
        ];
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            &mut draw,
        )
        .drop_without_applying_deltas();
    }
    assert_eq!(reading.text[0], recovered);
    assert!(reading.edited() && reading.message().is_none());
    let editor = reading.id.with(0_usize).with("text");
    let range = egui::TextEdit::load_state(&ctx, editor)
        .unwrap()
        .cursor
        .char_range()
        .unwrap();
    assert_eq!(range.primary, range.secondary);
    assert_eq!(range.primary, egui::text::CCursor::new(72_usize * 2 + 1));
}
