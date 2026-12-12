use super::*;
use crate::desktop::layout::{MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH, tests::tool_labels};

#[test]
fn the_profile_name_and_quality_policy_remain_readable_in_both_themes() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                workspace.preferences.name = "Book".into();
                workspace.preferences.section = ProfileSection::Recognition;
                workspace
                    .preferences
                    .store
                    .profiles
                    .insert("Book".into(), Default::default());
                for quality in [None, Some(100)] {
                    workspace.scanner.options.export.jpeg_quality = quality;
                    let mut draw = |ui: &mut egui::Ui| content(&mut workspace, ui);
                    tool_labels(&context, scale, size, &mut draw);
                    let labels = tool_labels(&context, scale, size, &mut draw);
                    let center = labels["Profile name"].center().y;
                    for item in ["Book", "Load…", "Update", "Delete"] {
                        let rect = labels.get(item).unwrap_or_else(|| {
                            panic!("{item} clipped at {scale} in {size:?}: {labels:?}")
                        });
                        assert!(
                            (rect.center().y - center).abs() <= 1.,
                            "{item} misaligned at {scale}"
                        );
                    }
                    assert!(labels["Profile name"].right() < labels["Book"].left());
                    if size == WINDOW_SIZE {
                        let notice = if quality.is_some() {
                            "Even at 100, JPEG reduces 16-bit pages to 8 bits."
                        } else {
                            "PDF keeps grayscale and 16-bit detail without loss."
                        };
                        for label in [
                            "Text recognition",
                            "PDF and JPEG quality",
                            RECOMPRESS,
                            notice,
                        ] {
                            assert!(
                                labels.contains_key(label),
                                "{label} clipped at {scale}: {labels:?}"
                            );
                        }
                        assert!(labels[RECOMPRESS].bottom() < labels[notice].top());
                        if quality.is_some() {
                            assert!(
                                (labels["JPEG quality"].center().y - labels["100"].center().y)
                                    .abs()
                                    <= 1.
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn recompression_can_be_enabled_and_cleared_without_changing_a_busy_profile() {
    let context = egui::Context::default();
    theme::configure(&context);
    let mut value = None;
    for (enabled, expected) in [
        (true, Some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY)),
        (false, Some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY)),
        (true, None),
    ] {
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::J,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::ALT,
                }],
                ..Default::default()
            };
            context
                .run_ui(input, |ui| {
                    ui.add_enabled_ui(enabled, |ui| quality(ui, &mut value));
                })
                .drop_without_applying_deltas();
        }
        assert_eq!(value, expected);
    }
}

#[test]
fn the_checkbox_label_toggles_the_same_export_policy_as_the_shortcut() {
    let context = egui::Context::default();
    theme::configure(&context);
    let mut value = Some(52);
    for expected in [None, Some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY)] {
        let labels = tool_labels(&context, 1., WINDOW_SIZE, |ui| quality(ui, &mut value));
        let pos = labels[RECOMPRESS].center();
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            context
                .run_ui(input, |ui| quality(ui, &mut value))
                .drop_without_applying_deltas();
        }
        assert_eq!(value, expected);
    }
}
