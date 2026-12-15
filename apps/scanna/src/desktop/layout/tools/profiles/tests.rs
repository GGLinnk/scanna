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
                workspace.preferences.section = ProfileSection::Quality;
                workspace
                    .preferences
                    .store
                    .profiles
                    .insert("Book".into(), Default::default());
                for quality in [None, Some(100)] {
                    workspace.scanner.options.export.jpeg_quality = quality;
                    workspace.scanner.options.export.jpeg_xl_quality = quality.map(|_| 72);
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
                    let row = labels["Output"].center().y;
                    let mut right = labels["Output"].right();
                    for tab in ["Quality", "Recognition", "Automation", "Devices"] {
                        let tab = labels[tab];
                        assert!((tab.center().y - row).abs() <= 1., "{scale} in {size:?}");
                        assert!(tab.left() - right >= theme::SECTION_SPACE, "{tab:?}");
                        right = tab.right();
                    }
                    assert!(labels.contains_key("JPEG XL quality"));
                    if size == WINDOW_SIZE {
                        let notice = if quality.is_some() {
                            "Even at 100, JPEG reduces 16-bit pages to 8 bits."
                        } else {
                            "PDF keeps grayscale and 16-bit detail without loss."
                        };
                        let mode = if quality.is_some() {
                            "Lossy compression"
                        } else {
                            "Lossless at 100. Lower levels discard detail."
                        };
                        for label in [
                            "JPEG XL",
                            mode,
                            "All levels preserve transparency and bit depth.",
                            "PDF and JPEG quality",
                            RECOMPRESS,
                            notice,
                        ] {
                            assert!(
                                labels.contains_key(label),
                                "{label} clipped at {scale}: {labels:?}"
                            );
                        }
                        assert!(labels["JPEG XL quality"].bottom() < labels[mode].top());
                        assert!(labels[RECOMPRESS].bottom() < labels[notice].top());
                        let level = if quality.is_some() { "72" } else { "100" };
                        assert!(
                            (labels["JPEG XL quality"].center().y - labels[level].center().y).abs()
                                <= 1.
                        );
                        if quality.is_some() {
                            let link = labels["Restore lossless"];
                            assert!(
                                labels[mode].right() + theme::SECTION_SPACE <= link.left(),
                                "{mode:?} at {scale}: {link:?}"
                            );
                            assert!((labels[mode].center().y - link.center().y).abs() <= 1.);
                            assert!(
                                (labels["JPEG quality"].center().y - labels["100"].center().y)
                                    .abs()
                                    <= 1.
                            );
                            assert!((labels["72"].left() - labels["100"].left()).abs() < 12.);
                        }
                    }
                }
            }
        }
    }
}

fn draw_quality(ui: &mut egui::Ui, value: &mut Option<u8>) {
    let mut settings = scanna::ExportSettings {
        jpeg_quality: *value,
        ..Default::default()
    };
    let key = quality::shortcut(ui);
    quality::show(ui, &mut settings, key);
    *value = settings.jpeg_quality;
}

#[test]
fn jpeg_xl_shortcuts_move_focus_change_quality_and_restore_only_that_format() {
    use egui::{Key, Modifiers, accesskit::Role};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::Available {
        languages: Vec::new(),
    });
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::Q);
    view.run();
    assert!(
        view.get_by_role_and_label(Role::Slider, "JPEG XL quality")
            .is_focused()
    );
    assert_eq!(view.state().export_settings().jpeg_xl_quality, None);
    view.key_press(Key::ArrowLeft);
    view.run();
    assert_eq!(view.state().export_settings().jpeg_xl_quality, Some(99));
    view.get_by_label("Lossy compression");
    view.key_press_modifiers(Modifiers::ALT, Key::J);
    view.run();
    assert!(view.get_by_label(RECOMPRESS).is_focused());
    let jpeg = Some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY);
    assert_eq!(view.state().export_settings().jpeg_quality, jpeg);
    assert_eq!(view.state().export_settings().jpeg_xl_quality, Some(99));
    view.get_by_label("Restore lossless").click();
    view.run();
    assert_eq!(view.state().export_settings().jpeg_xl_quality, None);
    view.key_press(Key::ArrowLeft);
    view.run();
    assert_eq!(view.state().export_settings().jpeg_xl_quality, Some(99));
    view.key_press_modifiers(Modifiers::ALT, Key::R);
    view.run();
    view.get_by_label("Text recognition");
    view.key_press_modifiers(Modifiers::ALT, Key::X);
    view.run();
    assert!(
        view.get_by_role_and_label(Role::Slider, "JPEG XL quality")
            .is_focused()
    );
    assert_eq!(view.state().export_settings().jpeg_xl_quality, None);
    assert_eq!(view.state().export_settings().jpeg_quality, jpeg);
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
                    ui.add_enabled_ui(enabled, |ui| draw_quality(ui, &mut value));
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
        let labels = tool_labels(&context, 1., WINDOW_SIZE, |ui| draw_quality(ui, &mut value));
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
                .run_ui(input, |ui| draw_quality(ui, &mut value))
                .drop_without_applying_deltas();
        }
        assert_eq!(value, expected);
    }
}

fn reader_profile(status: scanna::SystemOcr) -> egui_kittest::Harness<'static, Workspace> {
    let mut workspace = Workspace::empty();
    workspace.preferences.languages = crate::desktop::workspace::Languages::Ready(status);
    let margin = 2. * f32::from(theme::PADDING);
    egui_kittest::Harness::builder()
        .with_size([
            MIN_TOOL_WIDTH - margin,
            WINDOW_SIZE[1] - margin - crate::desktop::layout::TITLE_HEIGHT,
        ])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(|ui, workspace| content(workspace, ui), workspace)
}

#[test]
fn the_reader_and_language_lists_change_only_the_intended_fields() {
    use egui::{Key, Modifiers, accesskit::Role};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::Available {
        languages: vec!["en-US".into(), "fr-FR".into()],
    });
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::R);
    view.run();
    view.get_by_role_and_label(Role::ComboBox, "Reader").click();
    view.run();
    let shortcut = view
        .ctx
        .format_shortcut(&egui::KeyboardShortcut::new(Modifiers::ALT, Key::A));
    view.get_by_label(&format!("Automatic {shortcut}")).click();
    view.run();
    assert_eq!(
        view.state().scanner.options.export.recognition.provider,
        scanna::OcrProvider::Automatic
    );
    view.get_by_role_and_label(Role::ComboBox, "Language")
        .click();
    view.run();
    view.get_by_label("fr-FR").click();
    view.run();
    assert_eq!(
        view.state().scanner.options.export.recognition.language,
        "fr-FR"
    );
    view.get_by_role_and_label(Role::ComboBox, "Language")
        .click();
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::B);
    view.run();
    assert_eq!(
        view.state().scanner.options.export.recognition.language,
        "fr-FR"
    );
    view.get_by_label("System default").click();
    view.run();
    assert!(
        view.state()
            .scanner
            .options
            .export
            .recognition
            .language
            .is_empty()
    );
    assert_eq!(view.state().scanner.options.export.jpeg_quality, None);
}

#[test]
fn portable_profiles_explain_fallback_and_keep_manual_tags_until_the_reader_changes() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::PackageRequired);
    view.run();
    for key in [Key::R, Key::A, Key::L] {
        view.key_press_modifiers(Modifiers::ALT, key);
        view.run();
    }
    view.get_by_label_contains("Automatic uses Bundled here");
    view.get_by_label("Language").type_text("fr-FR");
    view.run();
    assert_eq!(
        view.state().scanner.options.export.recognition.language,
        "fr-FR"
    );
    view.key_press_modifiers(Modifiers::ALT, Key::B);
    view.run();
    assert_eq!(
        view.state().scanner.options.export.recognition.provider,
        scanna::OcrProvider::Bundled
    );
    assert!(
        view.state()
            .scanner
            .options
            .export
            .recognition
            .language
            .is_empty()
    );
}

#[test]
fn grouping_and_naming_are_available_before_expanding_advanced_output() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::ManualLanguage);
    view.run();
    view.get_by_label("Pages per file");
    view.get_by_label("Separate document for each group")
        .click();
    view.run();
    assert!(view.state().scanner.options.batch.per_group);
    view.key_press_modifiers(Modifiers::ALT, Key::G);
    view.run();
    assert!(!view.state().scanner.options.batch.per_group);
    view.key_press_modifiers(Modifiers::ALT, Key::N);
    view.run();
    let shortcut = Modifiers::COMMAND
        | if cfg!(target_os = "macos") {
            Modifiers::MAC_CMD
        } else {
            Modifiers::CTRL
        };
    view.key_press_modifiers(shortcut, Key::A);
    view.run();
    view.event(egui::Event::Text("{group}/Part {counter:02}".into()));
    view.run();
    assert_eq!(
        view.state().scanner.options.output.template,
        "{group}/Part {counter:02}"
    );
    let sample = std::path::Path::new("Scanna").join("Part 01.pdf");
    view.get_by_label(&format!("Example   {}", sample.display()));
}

#[test]
fn the_initial_height_fits_the_parent_even_at_the_top_of_the_desktop() {
    assert_eq!(opening_size(580.), [600., 580.]);
    assert_eq!(opening_size(623.), [600., 623.]);
    assert_eq!(opening_size(780.), WINDOW_SIZE);
    assert_eq!(opening_size(0.)[1], MIN_TOOL_HEIGHT);
}

#[test]
fn the_airscan_address_and_both_limits_fit_the_narrowest_window() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [
                WINDOW_SIZE,
                [MIN_TOOL_WIDTH, WINDOW_SIZE[1]],
                [600., 580.],
                [MIN_TOOL_WIDTH, 580.],
            ] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                workspace
                    .scanner
                    .select_device(scanna::Scanner::airscan("https://scanner.local").unwrap());
                workspace.preferences.section = ProfileSection::Devices;
                workspace.preferences.address = "https://scanner.local/eSCL".into();
                workspace.preferences.timeouts = Some(
                    scanna::AirScanTimeouts {
                        header_seconds: u32::MAX.try_into().unwrap(),
                        page_seconds: (u32::MAX - 1).try_into().unwrap(),
                    }
                    .into(),
                );
                let mut draw = |ui: &mut egui::Ui| content(&mut workspace, ui);
                tool_labels(&context, scale, size, &mut draw);
                let labels = tool_labels(&context, scale, size, &mut draw);
                let notice = "Maintenance is unavailable for this connection.";
                assert!(!labels.contains_key("Check available actions"));
                let maintenance = labels[notice];
                #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
                if size[1] == WINDOW_SIZE[1] {
                    let field = labels["SANE limit per side (MiB)"];
                    let hint = labels["This session only. Input and decoded pixels must each fit."];
                    assert!(maintenance.bottom() < field.top() && field.bottom() < hint.top());
                }
                workspace.preferences.timeouts.as_mut().unwrap().headers = "0".into();
                let invalid = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                assert!(invalid.contains_key("Revert"));
                assert_eq!(maintenance, invalid[notice]);
                workspace.scanner.select_device(scanna::Scanner::sample());
                let sample = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                assert!(sample.contains_key("Check available actions"));
                for row in [
                    &["https://scanner.local/eSCL", "Connect", "Discover"][..],
                    &["Response (s)", "4294967295", "Full page (s)", "4294967294"][..],
                ] {
                    let mut centers = Vec::new();
                    for key in row {
                        let rect = labels.get(*key).unwrap_or_else(|| {
                            panic!("{key} clipped at {scale} in {size:?}. Visible {labels:?}")
                        });
                        assert!(rect.left() >= 0., "Left edge for {key} {rect:?}");
                        centers.push(rect.center().y);
                    }
                    for pair in row.windows(2) {
                        assert!(
                            labels[pair[0]].right() < labels[pair[1]].left(),
                            "Reading order for {pair:?} {labels:?}"
                        );
                    }
                    assert!(
                        centers
                            .iter()
                            .all(|center| (center - centers[0]).abs() <= 1.),
                        "{row:?} at {scale} in {size:?} {centers:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn airscan_shortcut_moves_to_the_response_field_and_tab_reaches_the_page_limit() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::Available {
        languages: Vec::new(),
    });
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::W);
    view.run();
    assert!(view.get_by_label("Response (s)").is_focused());
    view.key_press(Key::Tab);
    view.run();
    assert!(view.get_by_label("Full page (s)").is_focused());
}

#[test]
fn invalid_seconds_keep_both_limits_and_a_valid_edit_commits_only_on_exit() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    use scanna::AirScanTimeouts;
    let active = AirScanTimeouts::DEFAULT;
    let mut view = egui_kittest::Harness::builder()
        .with_size([MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT])
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (fields, limits, enabled)| {
                ui.add_enabled_ui(*enabled, |ui| {
                    if let Some(new) = timing::show(ui, fields, *limits, false) {
                        *limits = new;
                    }
                });
            },
            (
                crate::desktop::workspace::TimeoutFields::from(active),
                active,
                true,
            ),
        );
    view.run();
    let label = "Full page (s)";
    for value in ["0", "120"] {
        view.get_by_label(label).click();
        view.run();
        view.key_press_modifiers(Modifiers::COMMAND, Key::A);
        view.run();
        view.get_by_label(label).type_text(value);
        view.run();
        assert_eq!(view.state().1, active);
        view.key_press(Key::Enter);
        view.run();
        if value == "0" {
            view.get_by_label_contains("Limits unchanged");
            assert_eq!(view.state().1, active);
            view.get_by_label("Revert").click();
            view.run();
            assert_eq!(view.state().0.limits(), Some(active));
        }
    }
    assert_eq!(view.state().1.page_seconds.get(), 120);
    assert_eq!(view.state().1.header_seconds, active.header_seconds);
    view.state_mut().2 = false;
    view.run();
    view.get_by_label(label).click();
    view.run();
    assert!(!view.get_by_label(label).is_focused());
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn the_sane_shortcut_reaches_the_field_and_returns_to_airscan_without_an_edit() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::Available {
        languages: Vec::new(),
    });
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::M);
    view.run();
    assert!(view.get_by_label("SANE limit per side (MiB)").is_focused());
    view.key_press_modifiers(Modifiers::ALT, Key::W);
    view.run();
    assert!(view.get_by_label("Response (s)").is_focused());
    assert_eq!(
        view.state().preferences.sane_page_mib.as_deref(),
        Some(
            scanna::SanePageLimit::current()
                .mebibytes
                .to_string()
                .as_str()
        )
    );
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn the_full_sane_limit_and_shortcut_are_aligned_above_inline_feedback() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut draft = u32::MAX.to_string();
                let mut draw = |ui: &mut egui::Ui| {
                    let _ = sane::show(ui, &mut draft, scanna::SanePageLimit::DEFAULT, false);
                };
                tool_labels(&context, scale, size, &mut draw);
                let labels = tool_labels(&context, scale, size, &mut draw);
                let caption = labels["SANE limit per side (MiB)"];
                let number = labels["4294967295"];
                let shortcut = labels[&context.format_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::ALT,
                    egui::Key::M,
                ))];
                assert!(caption.right() < number.left() && number.right() < shortcut.left());
                for rect in [caption, shortcut] {
                    assert!((rect.center().y - number.center().y).abs() <= 1.);
                }
                draft = "0".into();
                let invalid = tool_labels(&context, scale, size, |ui| {
                    let _ = sane::show(ui, &mut draft, scanna::SanePageLimit::DEFAULT, false);
                });
                assert_eq!(invalid["SANE limit per side (MiB)"], caption);
                assert!(invalid["Revert"].top() > number.bottom());
                let error = invalid["Use whole MiB above zero. Limit unchanged."];
                let revert = invalid["Revert"];
                assert!(error.right() < revert.left(), "{error:?} {revert:?}");
                assert!((error.center().y - revert.center().y).abs() <= 1.);
            }
        }
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn the_compact_window_shows_an_invalid_limit_and_revert_on_the_first_scrolled_frame() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [[600., 580.], [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                workspace.preferences.section = ProfileSection::Devices;
                workspace.preferences.sane_page_mib = Some("0".into());
                tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                focus_device_field(&context, scale, size, &mut workspace, egui::Key::M);
                let labels = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                for key in [
                    "SANE limit per side (MiB)",
                    "0",
                    "Use whole MiB above zero. Limit unchanged.",
                    "Revert",
                ] {
                    assert!(
                        labels.contains_key(key),
                        "{key} clipped at {scale} in {size:?}. Visible {labels:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_scan_limit_shortcut_reaches_both_fields_without_changing_the_reader() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::Available {
        languages: Vec::new(),
    });
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    assert!(view.get_by_label("Sides").is_focused());
    view.key_press(Key::Tab);
    view.run();
    assert!(view.get_by_label("Total (MiB)").is_focused());
    view.key_press_modifiers(Modifiers::ALT, Key::W);
    view.run();
    assert!(view.get_by_label("Response (s)").is_focused());
}

#[test]
fn invalid_scan_limits_restore_as_a_pair_and_never_change_a_busy_scan() {
    use crate::desktop::workspace::ScanFields;
    use egui::{Key, Modifiers};
    use egui_kittest::{Harness, kittest::Queryable};
    use scanna::ScanLimits;
    let active = ScanLimits::DEFAULT;
    let mut view = Harness::builder()
        .with_size([MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT])
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (fields, limits, enabled)| {
                ui.add_enabled_ui(*enabled, |ui| {
                    if let Some(new) = scan_limits::show(ui, fields, *limits, false) {
                        *limits = new;
                    }
                });
            },
            (ScanFields::from(active), active, true),
        );
    view.run();
    for (field, value, message) in [
        ("Sides", "0", "Sides must be greater than zero."),
        ("Total (MiB)", "0.5", "Use a whole number for Total (MiB)."),
        ("Sides", "4294967296", "Sides cannot exceed 4294967295."),
        ("Sides", "42", ""),
    ] {
        view.get_by_label(field).click();
        view.run();
        view.key_press_modifiers(Modifiers::COMMAND, Key::A);
        view.run();
        view.get_by_label(field).type_text(value);
        view.run();
        assert_eq!(view.state().1, active);
        view.key_press(Key::Enter);
        view.run();
        if !message.is_empty() {
            view.get_by_label(message);
            assert_eq!(view.state().1, active);
            view.get_by_label("Restore limits").click();
            view.run();
            assert_eq!(view.state().0.limits().unwrap(), active);
            assert!(view.get_by_label(field).is_focused());
        }
    }
    assert_eq!(view.state().1.sides.get(), 42);
    assert_eq!(view.state().1.mebibytes, active.mebibytes);
    view.state_mut().2 = false;
    view.run();
    view.get_by_label("Total (MiB)").click();
    view.run();
    assert!(!view.get_by_label("Total (MiB)").is_focused());
}

#[test]
fn the_scan_limits_and_their_inline_error_fit_after_the_first_scroll() {
    use crate::desktop::workspace::ScanFields;
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT], [600., 580.]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                workspace.preferences.section = ProfileSection::Devices;
                tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                focus_device_field(&context, scale, size, &mut workspace, egui::Key::S);
                let initial = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                let description = "Per scan, including blank sides. Size uses decoded pixels.";
                assert!(
                    initial.contains_key(description),
                    "{scale} {size:?} {initial:?}"
                );
                assert!(initial[description].top() > initial["Sides"].bottom());
                workspace.preferences.scan_limits = Some(ScanFields {
                    sides: "4294967295".into(),
                    mebibytes: "4294967294".into(),
                });
                let labels = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                assert_eq!(initial["Sides"], labels["Sides"]);
                let row = ["Sides", "4294967295", "Total (MiB)", "4294967294"];
                for pair in row.windows(2) {
                    let first = labels[pair[0]];
                    let next = labels[pair[1]];
                    assert!(first.right() < next.left());
                    assert!((first.center().y - next.center().y).abs() <= 1.);
                }
                let prompt = labels["Press Enter or leave the field to apply for this session."];
                assert!(prompt.top() > labels["Sides"].bottom());
                workspace.preferences.scan_limits.as_mut().unwrap().sides = "0".into();
                let invalid = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                let error = invalid["Sides must be greater than zero."];
                let revert = invalid["Restore limits"];
                assert_eq!(invalid["Sides"], labels["Sides"]);
                assert!(error.right() < revert.left() && error.top() > invalid["Sides"].bottom());
                assert!((error.center().y - revert.center().y).abs() <= 1.);
            }
        }
    }
}

fn focus_device_field(
    context: &egui::Context,
    scale: f32,
    size: [f32; 2],
    workspace: &mut Workspace,
    key: egui::Key,
) {
    tool_labels(context, scale, size, |ui| {
        ui.input_mut(|input| {
            input.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::ALT,
            })
        });
        content(workspace, ui);
    });
}

#[test]
fn the_page_shortcut_reaches_both_fields_without_changing_the_scan_settings() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;
    let mut view = reader_profile(scanna::SystemOcr::ManualLanguage);
    view.run();
    view.key_press_modifiers(Modifiers::ALT, Key::U);
    view.run();
    assert!(view.get_by_label("Input bytes").is_focused());
    view.key_press(Key::Tab);
    view.run();
    assert!(view.get_by_label("Pixels").is_focused());
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    assert!(view.get_by_label("Sides").is_focused());
    assert_eq!(
        view.state()
            .preferences
            .page_limits
            .as_ref()
            .unwrap()
            .limits()
            .unwrap(),
        scanna::PageLimits::current()
    );
}

#[test]
fn a_page_draft_keeps_the_pair_until_valid_and_restores_the_invalid_field() {
    use crate::desktop::workspace::PageFields;
    use egui::{Key, Modifiers};
    use egui_kittest::{Harness, kittest::Queryable};
    let active = scanna::PageLimits::DEFAULT;
    let mut view = Harness::builder()
        .with_size([MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT])
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (fields, limits, enabled)| {
                ui.add_enabled_ui(*enabled, |ui| {
                    if let Some(new) = page_limits::show(ui, fields, *limits, false) {
                        *limits = new;
                    }
                });
            },
            (PageFields::from(active), active, true),
        );
    view.run();
    for (field, value, message) in [
        ("Input bytes", "0", "Input bytes must be greater than zero."),
        ("Pixels", "0.5", "Use a whole number for Pixels."),
        (
            "Pixels",
            "18446744073709551616",
            "Pixels cannot exceed 18446744073709551615.",
        ),
        ("Input bytes", "4294967296", ""),
    ] {
        view.get_by_label(field).click();
        view.run();
        view.key_press_modifiers(Modifiers::COMMAND, Key::A);
        view.run();
        view.get_by_label(field).type_text(value);
        view.run();
        assert_eq!(view.state().1, active);
        view.key_press(Key::Enter);
        view.run();
        if !message.is_empty() {
            view.get_by_label(message);
            assert_eq!(view.state().1, active);
            view.get_by_label("Restore page limits").click();
            view.run();
            assert!(view.get_by_label(field).is_focused());
            assert_eq!(view.state().0.limits().unwrap(), active);
        }
    }
    assert_eq!(view.state().1.bytes.get(), 4294967296);
    assert_eq!(view.state().1.pixels, active.pixels);
    view.state_mut().2 = false;
    view.run();
    view.get_by_label("Pixels").click();
    view.run();
    assert!(!view.get_by_label("Pixels").is_focused());
}

#[test]
fn page_fields_and_recovery_fit_after_scrolling_in_both_themes() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT], [600., 580.]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                workspace.preferences.section = ProfileSection::Devices;
                tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                focus_device_field(&context, scale, size, &mut workspace, egui::Key::U);
                let normal = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                let row = ["Input bytes", "1000000000", "Pixels", "250000000"];
                for pair in row.windows(2) {
                    let first = normal[pair[0]];
                    let next = normal[pair[1]];
                    assert!(first.right() < next.left());
                    assert!((first.center().y - next.center().y).abs() <= 1.);
                }
                assert!(normal["Page limits"].bottom() < normal["Input bytes"].top());
                let help = "Bytes apply per stream. Pixels count per decoded side.";
                assert!(normal[help].top() > normal["Input bytes"].bottom());
                workspace.preferences.page_limits.as_mut().unwrap().pixels = "0".into();
                let invalid = tool_labels(&context, scale, size, |ui| content(&mut workspace, ui));
                let message = "Pixels must be greater than zero.";
                assert!(
                    invalid.contains_key(message) && invalid.contains_key("Restore page limits"),
                    "{appearance:?} {scale} {size:?} {invalid:?}"
                );
                let error = invalid[message];
                let restore = invalid["Restore page limits"];
                assert_eq!(normal["Input bytes"], invalid["Input bytes"]);
                assert!((normal[help].center().y - error.center().y).abs() <= 1.);
                assert!(error.top() > invalid["Pixels"].bottom());
                assert!(error.right() < restore.left(), "{error:?} {restore:?}");
                assert!((error.center().y - restore.center().y).abs() <= 1.);
            }
        }
    }
}
