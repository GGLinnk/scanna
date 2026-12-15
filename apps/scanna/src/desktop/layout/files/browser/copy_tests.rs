//! Check session scope and placement in the page copy window.

use super::{super::copies::CopyDraft, Browser, FileMode};
use crate::desktop::{Workspace, layout::tests::tool_labels, theme};
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use scanna::ExportFormat;

const OPTION: &str = "Include group names";

fn draft(mode: &FileMode) -> &CopyDraft {
    let FileMode::Copies(draft) = mode else {
        unreachable!()
    };
    draft
}

fn session(feeder: bool) -> (Workspace, FileMode, Browser) {
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    if feeder {
        assert!(workspace.configure_feeder_series("duplex", 0, None));
    }
    let mode = FileMode::Copies(Box::new(CopyDraft::new(&workspace)));
    let browser = Browser {
        folder_state: super::FolderState::Ready,
        directory: "Receipts".into(),
        ..Default::default()
    };
    (workspace, mode, browser)
}

#[test]
fn an_unconfirmed_copy_directory_prevents_a_scan() {
    let (workspace, mode, browser) = session(false);
    let mut view = Harness::builder()
        .with_size([728., 424.])
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (workspace, mode, browser)| {
                assert!(browser.show(ui, mode, true, workspace).is_none());
            },
            (workspace, mode, browser),
        );
    view.run();
    view.key_press_modifiers(Modifiers::COMMAND, Key::L);
    view.run();
    view.get_by_label("Folder path").type_text("Missing");
    view.run();
    assert!(view.get_by_label("Scan now").accesskit_node().is_disabled());
    view.state_mut().2.folder_state =
        super::FolderState::Unavailable("Could not open this folder.".into());
    // Move out of the path field, where Enter retries navigation.
    view.get_by_label("Scan series").click();
    view.run();
    assert!(
        view.get_by_label("Start series")
            .accesskit_node()
            .is_disabled()
    );
    view.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    view.run();
    assert!(view.state().2.folder_state.issue().is_some());
    assert!(view.state().0.active_scan().is_none());
    assert_eq!(view.state().2.address, "Missing");
}

#[test]
fn starting_a_scan_requires_confirmation_with_the_current_source() {
    let (workspace, mode, browser) = session(false);
    let mut view = Harness::builder()
        .with_size([728., 424.])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (workspace, mode, browser, started)| {
                if !*started {
                    *started = browser.show(ui, mode, true, workspace).is_some();
                }
            },
            (workspace, mode, browser, false),
        );
    view.run();
    assert!(view.query_by_label(OPTION).is_none());
    view.key_press_modifiers(Modifiers::ALT, Key::I);
    view.run();
    assert!(!draft(&view.state().1).keep_groups);
    view.get_by_label(OPTION).click();
    view.run();
    assert!(draft(&view.state().1).keep_groups);
    view.key_press_modifiers(Modifiers::ALT, Key::I);
    view.run();
    assert!(view.query_by_label(OPTION).is_none());
    assert!(!draft(&view.state().1).keep_groups);
    for _ in 1..scanna::PageCopies::FORMATS.len() {
        view.key_press_modifiers(Modifiers::ALT, Key::I);
        view.run();
    }
    assert!(!draft(&view.state().1).keep_groups);
    view.key_press_modifiers(Modifiers::ALT, Key::G);
    view.run();
    assert!(draft(&view.state().1).keep_groups);
    view.get_by_label("Scan series").click();
    view.run();
    view.get_by_label("Start series");
    view.key_press(Key::Enter);
    view.run();
    assert!(!view.state().3);
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    view.get_by_label("Scan now");
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    view.state_mut().0.scanner.capture_limit += 1;
    view.run();
    view.get_by_label("Update settings");
    assert!(view.query_by_label(OPTION).is_none());
    assert!(!draft(&view.state().1).keep_groups);
    view.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    view.run();
    assert!(!view.state().3);
    view.key_press_modifiers(Modifiers::ALT, Key::U);
    view.run();
    view.get_by_label("Scan now");
    assert_eq!(draft(&view.state().1).format, ExportFormat::Tiff);
    assert!(!draft(&view.state().1).series);
    assert!(!draft(&view.state().1).keep_groups);
    view.state_mut().0.export_format = ExportFormat::Jpeg;
    view.run();
    view.get_by_label("Update settings").click();
    view.run();
    view.get_by_label(OPTION).click();
    view.run();
    assert!(draft(&view.state().1).keep_groups);
    assert!(!view.state().3);
    view.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    view.run();
    assert!(view.state().3);
}

#[test]
fn source_options_and_privacy_notice_fit_above_the_actions() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [[500., 370.], [760., 494.]] {
                for feeder in [true, false] {
                    let context = egui::Context::default();
                    context.set_theme(appearance);
                    theme::configure(&context);
                    for format in [ExportFormat::Png, ExportFormat::Tiff] {
                        let (mut workspace, _, mut browser) = session(feeder);
                        workspace.scanner.skip_blank_backs = feeder;
                        let mut draft = CopyDraft::new(&workspace);
                        draft.format = format;
                        let mut mode = FileMode::Copies(Box::new(draft));
                        let mut draw = |ui: &mut egui::Ui| {
                            assert!(browser.show(ui, &mut mode, true, &workspace).is_none());
                        };
                        tool_labels(&context, scale, size, &mut draw);
                        let labels = tool_labels(&context, scale, size, &mut draw);
                        let checkbox = if feeder {
                            "Repeat batches"
                        } else {
                            "Scan series"
                        };
                        assert!(!labels.keys().any(|label| label.starts_with("Alt+")));
                        let row = ["Image", format.label(), checkbox].map(|key| labels[key]);
                        for pair in row.windows(2) {
                            assert!(pair[0].right() < pair[1].left(), "{pair:?}");
                            assert!(
                                (pair[0].center().y - pair[1].center().y).abs() <= 1.,
                                "{pair:?}"
                            );
                        }
                        assert!(row[2].right() < size[0], "{row:?}");
                        assert!(labels["Folder"].bottom() < row[0].top());
                        let notice = labels["Unencrypted"];
                        let start = labels["Scan now"];
                        assert!(row[0].bottom() < notice.top() && notice.bottom() < start.top());
                        assert!(
                            labels["Cancel"].right() < start.left() && start.bottom() <= size[1]
                        );
                        if format == ExportFormat::Tiff {
                            let group = labels[OPTION];
                            assert!(notice.right() < group.left());
                            assert!((group.center().y - notice.center().y).abs() <= 1.);
                            if feeder {
                                let backs = labels
                                    .get("All backs kept")
                                    .or_else(|| labels.get("Copies include backs before blank filtering."))
                                    .unwrap_or_else(|| {
                                        panic!("Missing back notice at {size:?} and {scale}: {labels:?}")
                                    });
                                assert!(
                                    group.right() < backs.left()
                                        && (backs.center().y - group.center().y).abs() <= 1.
                                );
                            }
                        } else {
                            assert!(!labels.contains_key(OPTION));
                        }
                    }
                }
            }
        }
    }
}
