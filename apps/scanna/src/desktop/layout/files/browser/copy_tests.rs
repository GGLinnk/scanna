//! Check session scope and placement in the page copy window.

use super::{super::copies::CopyDraft, Browser, FileMode};
use crate::desktop::{Workspace, layout::tests::tool_labels, theme};
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};
use scanna::ExportFormat;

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
        ready: true,
        directory: "Receipts".into(),
        ..Default::default()
    };
    (workspace, mode, browser)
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
    view.key_press_modifiers(Modifiers::ALT, Key::I);
    view.run();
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
    view.get_by_label("Review settings");
    view.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    view.run();
    assert!(!view.state().3);
    view.key_press_modifiers(Modifiers::ALT, Key::U);
    view.run();
    view.get_by_label("Scan now");
    let FileMode::Copies(draft) = &view.state().1 else {
        unreachable!()
    };
    assert_eq!(draft.format, ExportFormat::Tiff);
    assert!(!draft.series);
    view.state_mut().0.export_format = ExportFormat::Jpeg;
    view.run();
    view.get_by_label("Review settings").click();
    view.run();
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
                    let (workspace, mut mode, mut browser) = session(feeder);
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
                    let row = ["Image", "PNG", "Alt+I", checkbox, "Alt+S"].map(|key| labels[key]);
                    for pair in row.windows(2) {
                        assert!(pair[0].right() < pair[1].left(), "{pair:?}");
                        assert!(
                            (pair[0].center().y - pair[1].center().y).abs() <= 1.,
                            "{pair:?}"
                        );
                    }
                    assert!(row[4].right() < size[0], "{row:?}");
                    assert!(labels["Folder"].bottom() < row[0].top());
                    let notice = labels["Unencrypted"];
                    let start = labels["Scan now"];
                    assert!(row[0].bottom() < notice.top() && notice.bottom() < start.top());
                    assert!(labels["Cancel"].right() < start.left() && start.bottom() <= size[1]);
                }
            }
        }
    }
}
