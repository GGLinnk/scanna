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
                    reading.state = state;
                    reading.edited = edited;
                    let message = feedback(&reading, source).to_owned();
                    let mut draw = |ui: &mut egui::Ui| {
                        assert!(content(ui, &mut reading, source, true) == Action::None)
                    };
                    tool_labels(&context, scale, size, &mut draw);
                    let labels = tool_labels(&context, scale, size, &mut draw);
                    let actions: &[&str] = if state == ReadingState::Confirm {
                        &["Keep edits", "Replace edits"]
                    } else if source == Source::Current && edited {
                        &["Copy all", "Copy page", "Apply edits", "Read again"]
                    } else {
                        &["Copy all", "Copy page", "Read again"]
                    };
                    for &key in ["Page 1 of 2", "Book", "Previous", "Next", &message]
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
                    assert!(labels[message.as_str()].bottom() < labels[actions[0]].top());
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
    reading.edited = true;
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
    reading.edited = true;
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
