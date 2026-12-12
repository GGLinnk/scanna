use super::*;
use crate::desktop::layout::tests::tool_labels;
use scanna::{OcrProvider, Page, Recognition};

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
                for state in [
                    ReadingState::Ready,
                    ReadingState::Confirm,
                    ReadingState::Pending,
                    ReadingState::Failed,
                ] {
                    reading.state = state;
                    reading.edited = state != ReadingState::Ready;
                    let message = feedback(&reading, false);
                    let mut draw =
                        |ui: &mut egui::Ui| assert!(!content(ui, &mut reading, false, true));
                    tool_labels(&context, scale, size, &mut draw);
                    let labels = tool_labels(&context, scale, size, &mut draw);
                    let actions: &[&str] = if state == ReadingState::Confirm {
                        &["Keep edits", "Replace edits"]
                    } else {
                        &["Copy all", "Copy page", "Read again"]
                    };
                    for &key in ["Page 1 of 2", "Book", "Previous", "Next", message]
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
                    assert!(labels[message].bottom() < labels[actions[0]].top());
                }
            }
        }
    }
}

#[test]
fn copy_shortcuts_keep_the_page_boundaries_and_use_the_corrected_text() {
    let ctx = egui::Context::default();
    let mut reading = blank_pair();
    reading.text = vec!["corrected".into(), "next".into()];
    reading.edited = true;
    for (key, expected) in [(Key::P, "corrected"), (Key::C, "corrected\n\nnext")] {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::ALT,
            }],
            ..Default::default()
        };
        let frame = ctx.run_ui(input, |ui| {
            content(ui, &mut reading, true, true);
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
