use super::*;
use crate::desktop::layout::{MIN_TOOL_WIDTH, tests::tool_labels};

#[test]
fn an_open_report_keeps_its_context_until_another_report_is_requested() {
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    workspace.status = Status::failure(
        "First error",
        &scanna::DocumentError::RecognitionUnavailable,
    );
    open_details(&mut workspace, &context);
    workspace.status = Status::message("Rotated one page");
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "First error"
    );
    open_details(&mut workspace, &context);
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "First error"
    );
    workspace.status = Status::failure("Second error", &scanna::DocumentError::InvalidDestination);
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "First error"
    );
    open_details(&mut workspace, &context);
    let shown = workspace.operation_details.as_ref().unwrap();
    assert_eq!(shown.text, "Second error");
    assert_eq!(shown.details, workspace.status.details);
}

#[test]
fn the_blocked_call_count_clears_without_replacing_the_scan_report() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };
    for scale in [1., 1.25, 1.5, 2.] {
        let mut view = Harness::builder()
            .with_size([880., 58.])
            .with_pixels_per_point(scale)
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, (workspace, count)| status_row(workspace, ui, *count),
                (Workspace::empty(), 1),
            );
        view.get_by_label("Wait for the driver before retrying.");
        assert!(view.query_by_label("Ready").is_none());
        view.state_mut().0.status = Status::message("Kept 2 pages.");
        for (count, label) in [
            (1, "1 stalled scanner request"),
            (2, "2 stalled scanner requests"),
        ] {
            view.state_mut().1 = count;
            view.step();
            let notice = view.get_by_label(label);
            assert_eq!(
                notice.accesskit_node().role(),
                egui::accesskit::Role::Status
            );
            let report = view.get_by_label("Kept 2 pages.").rect();
            assert!(report.right() + theme::SECTION_SPACE < notice.rect().left());
            assert!((report.center().y - notice.rect().center().y).abs() <= 1.);
        }
        view.state_mut().1 = 0;
        view.step();
        assert!(view.query_by_label_contains("stalled scanner").is_none());
        view.get_by_label("Kept 2 pages.");
    }
}

#[test]
fn status_text_and_recovery_actions_keep_their_anchors_when_reports_change() {
    use egui_kittest::{Harness, kittest::Queryable};
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut view = Harness::builder()
                .with_size([880., 110.])
                .with_pixels_per_point(scale)
                .with_context_setup(theme::configure)
                .build_ui_state(
                    |ui, (workspace, count)| {
                        status_row(workspace, ui, *count);
                        ui.label("Below");
                    },
                    (Workspace::empty(), 0),
                );
            view.ctx.set_theme(appearance);
            view.run();
            let origin = view.get_by_label("Ready").rect();
            let below = view.get_by_label("Below").rect();
            let mut details = None;
            let mut undo = None;
            for (blocked, removed, saved) in [
                (0, false, false),
                (1, true, false),
                (27, true, false),
                (0, true, true),
                (0, true, false),
                (0, false, false),
            ] {
                let (workspace, count) = view.state_mut();
                *count = blocked;
                workspace.edits.removed = removed;
                workspace.status = if saved {
                    Status {
                        success: true,
                        files: vec!["Scan.pdf".into()].into(),
                        ..Status::message("Saved Scan.pdf")
                    }
                } else {
                    Status::scan_failure(&scanna::ScannerError::DriverIdle, 2, Some(true), Some(13))
                };
                let title = workspace.status.text.clone();
                view.run_steps(3);
                let label = view.get_by_label(&title).rect();
                assert!((origin.left() - label.left()).abs() <= 1.);
                assert!((origin.center().y - label.center().y).abs() <= 1.);
                assert_eq!(view.get_by_label("Below").rect(), below);
                let link = view
                    .get_by_label(if saved { "Saved files" } else { "Details" })
                    .rect();
                assert!((label.center().y - link.center().y).abs() <= 1.);
                if !saved {
                    assert_eq!(*details.get_or_insert(link), link);
                }
                if removed {
                    let action = view.get_by_label("Undo removal").rect();
                    assert_eq!(*undo.get_or_insert(action), action);
                    assert!(action.right() + theme::SECTION_SPACE < link.left());
                    if blocked > 0 {
                        let count = Status::quantity(blocked, "stalled scanner request");
                        let driver = view.get_by_label(&count).rect();
                        assert!(label.right() + theme::SECTION_SPACE < driver.left());
                        assert!(driver.right() + theme::SECTION_SPACE < action.left());
                        assert!((driver.center().y - action.center().y).abs() <= 1.);
                    }
                }
            }
        }
    }
}

#[test]
fn retry_reads_only_the_selected_device_after_the_driver_returns() {
    use egui_kittest::{Harness, kittest::Queryable};
    for keyboard in [false, true] {
        let mut workspace = Workspace::empty();
        let scanner = scanna::Scanner::sample();
        workspace.scanner.select_device(scanner.clone());
        workspace.scanner.status = Status::failure("Lookup failed.", &scanna::ScannerError::Busy);
        let mut view = Harness::builder()
            .with_size([880., 58.])
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, (workspace, count)| status_row(workspace, ui, *count),
                (workspace, 1),
            );
        let reload = "Reload scan sources";
        assert!(view.query_by_label(reload).is_none());
        view.state_mut().1 = 0;
        view.step();
        view.get_by_label("Could not load the scan sources.");
        assert!(view.query_by_label("Ready").is_none());
        if keyboard {
            view.get_by_label(reload).focus();
            view.step();
            assert!(view.get_by_label(reload).is_focused());
            view.key_press(egui::Key::Enter);
        } else {
            view.get_by_label(reload).click();
        }
        view.run();
        assert!(view.query_by_label(reload).is_none());
        view.get_by_label("Reading scanner settings");
        let workspace = &view.state().0;
        assert!(workspace.busy());
        assert_eq!(workspace.scanner.selected_device().unwrap().id, scanner.id);
        assert!(workspace.active_scan().is_none());
        assert!(workspace.document().pages().is_empty());
    }
}

#[test]
fn instructions_precede_wrapped_diagnostics_at_every_scale() {
    check_report(&Status {
        text: "Export failed. 2 pages still open.".into(),
        guidance: "Check the selected folder and file permissions.",
        details: vec![format!("{}.png", "WideFilename".repeat(10))],
        ..Status::default()
    });
}

#[test]
fn scan_recovery_instructions_fit_both_window_sizes() {
    for (issue, sides, hint) in [
        (
            scanna::ScannerError::FileSource,
            None,
            "Tools > Use image as scanner",
        ),
        (
            scanna::ScannerError::Interrupted,
            Some(false),
            "first missing sheet",
        ),
        (
            scanna::ScannerError::Interrupted,
            Some(true),
            "front and back",
        ),
        (
            scanna::ScannerError::DriverBlocked {
                action: "stop the scan",
            },
            Some(true),
            "Wait for the driver",
        ),
        (scanna::ScannerError::DriverIdle, None, "last page"),
        (
            scanna::PageLimitExceeded::Input(scanna::PageLimits::DEFAULT.bytes).into(),
            Some(true),
            "Page limits",
        ),
        (
            scanna::PageLimitExceeded::Pixels(scanna::PageLimits::DEFAULT.pixels).into(),
            None,
            "Page limits",
        ),
        (
            scanna::ScanLimitExceeded::Sides(scanna::ScanLimits::DEFAULT.sides).into(),
            Some(true),
            "Scan limits",
        ),
        (
            scanna::ScanLimitExceeded::Decoded(scanna::ScanLimits::DEFAULT.mebibytes).into(),
            None,
            "Scan limits",
        ),
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        (
            scanna::SanePageLimit::DEFAULT
                .check_bytes(u64::MAX)
                .unwrap_err(),
            Some(true),
            "SANE limit",
        ),
        (
            scanna::ScannerError::DriverIdle,
            Some(false),
            "first missing sheet",
        ),
        (
            scanna::ScannerError::DriverIdle,
            Some(true),
            "front and back",
        ),
        (
            scanna::ScannerError::Network(scanna::scanner::NetworkError::PageTimeout),
            Some(true),
            "AirScan wait times",
        ),
        (
            scanna::ScannerError::IncompleteDuplex,
            None,
            "front and back",
        ),
    ] {
        for total in [None, Some(127)] {
            let report = Status::scan_failure(&issue, 2, sides, total);
            if matches!(issue, scanna::ScannerError::DriverIdle) {
                assert!(report.text.ends_with("Scanner timed out."));
            }
            assert!(report.guidance.contains(hint));
            assert!(report.text.contains("Kept 2 pages"));
            assert!(!report.success);
            check_report(&report);
        }
    }
}

fn check_report(report: &Status) {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(theme);
            theme::configure(&context);
            for size in [DETAILS_SIZE, [MIN_TOOL_WIDTH, DETAILS_SIZE[1]]] {
                let draw = |ui: &mut egui::Ui| details(ui, report, &mut 0);
                tool_labels(&context, scale, size, draw);
                let labels = tool_labels(&context, scale, size, draw);
                let names = [
                    report.text.as_str(),
                    report.guidance,
                    "Technical details",
                    report.details[0].as_str(),
                ];
                for key in names {
                    assert!(
                        labels.contains_key(key),
                        "{key} clipped at {scale} in {size:?}. Visible labels {labels:?}"
                    );
                }
                for pair in names.windows(2) {
                    assert!(labels[pair[0]].bottom() < labels[pair[1]].top());
                }
            }
        }
    }
}

#[test]
fn duplex_timeout_guidance_opens_on_request_without_starting_another_scan() {
    use egui_kittest::{Harness, kittest::Queryable};
    for keyboard in [false, true] {
        let mut workspace = Workspace::empty();
        workspace.status =
            Status::scan_failure(&scanna::ScannerError::DriverIdle, 1, Some(true), None);
        let mut view = Harness::builder()
            .with_size([880., 58.])
            .with_context_setup(theme::configure)
            .build_ui_state(|ui, workspace| status_row(workspace, ui, 0), workspace);
        view.get_by_label("Kept 1 page. Scanner timed out.");
        assert!(view.state().operation_details.is_none());
        if keyboard {
            view.get_by_label("Details").focus();
            view.step();
            assert!(view.get_by_label("Details").is_focused());
            view.key_press(egui::Key::Enter);
        } else {
            view.get_by_label("Details").click();
        }
        view.run();
        let workspace = view.state();
        let report = workspace.operation_details.as_ref().unwrap();
        assert_eq!(report.text, workspace.status.text);
        assert!(report.guidance.contains("front and back"));
        assert!(workspace.active_scan().is_none());
    }
}

#[test]
fn status_updates_have_one_stable_live_region_and_leave_focus_alone() {
    use egui::accesskit::{Live, Role};
    let context = egui::Context::default();
    context.enable_accesskit();
    theme::configure(&context);
    let mut workspace = Workspace::empty();
    let mut last_id = None;
    let field = egui::Id::unique("working-field");
    let mut text = String::new();
    for message in [
        Status::message("Waiting for paper in the feeder."),
        Status::scan_failure(&scanna::ScannerError::Interrupted, 2, Some(true), Some(13)),
        Status::scan_failure(&scanna::ScannerError::DriverIdle, 2, Some(true), Some(13)),
        Status::message("Selection removed."),
        Status::message("Selection removed."),
    ] {
        workspace.edits.removed = message.text == "Selection removed.";
        workspace.status = message;
        let frame = context.run_ui(Default::default(), |ui| {
            let response = ui.add(egui::TextEdit::singleline(&mut text).id(field));
            if last_id.is_none() {
                response.request_focus();
            }
            status(&mut workspace, ui);
        });
        let tree = frame.platform_output.accesskit_update.as_ref().unwrap();
        let mut messages = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Status);
        let (id, node) = messages.next().expect("Missing status message");
        assert!(messages.next().is_none());
        assert_eq!(node.live(), Some(Live::Polite));
        assert!(node.is_live_atomic());
        assert_eq!(node.label(), Some(workspace.status.text.as_str()));
        assert_eq!(*id, *last_id.get_or_insert(*id));
        assert!(context.memory(|m| m.has_focus(field)));
        frame.drop_without_applying_deltas();
    }
}

#[test]
fn live_progress_counts_physical_sides_before_splitting_and_keeps_keyboard_focus() {
    use egui::accesskit::{Live, Role};
    let context = egui::Context::default();
    context.enable_accesskit();
    theme::configure(&context);
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(2);
    workspace.scanner.page_limit = 2;
    workspace.scanner.options.regions = scanna::Page::BOOK_SPREAD.to_vec();
    workspace.run_scan(false, &context);
    let transfer = workspace.active_scan().unwrap().clone();
    assert!(
        transfer
            .wait_timeout(std::time::Duration::from_secs(8))
            .unwrap()
    );
    assert_eq!(transfer.received(), 2);

    let input = egui::Id::unique("focus-before-transfer");
    let mut text = String::new();
    let mut previous = None;
    for label in [
        "Scanning  ·  2 sides received",
        "Stopping scan  ·  2 sides received",
    ] {
        let frame = context.run_ui(Default::default(), |ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut text).id(input));
            if previous.is_none() {
                field.request_focus();
            }
            status(&mut workspace, ui);
        });
        let tree = frame.platform_output.accesskit_update.as_ref().unwrap();
        let mut updates = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Status);
        let (id, node) = updates.next().unwrap();
        assert!(updates.next().is_none());
        assert_eq!(*id, *previous.get_or_insert(*id));
        assert_eq!(node.live(), Some(Live::Polite));
        assert!(node.is_live_atomic());
        assert_eq!(node.label(), Some(label));
        assert!(context.memory(|m| m.has_focus(input)));
        frame.drop_without_applying_deltas();
        transfer.cancel();
    }
    workspace.finish_pending_for_test(&context);
    assert!(workspace.active_scan().is_none());
    assert_eq!(workspace.document().output_views().count(), 4);
}

#[test]
fn the_report_follows_only_the_requested_copy_session() {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::Queryable;

    let folder = tempfile::tempdir().unwrap();
    let mut view = egui_kittest::Harness::builder()
        .with_size([880., 70.])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, workspace: &mut Workspace| {
                super::super::handle_menu(workspace, ui.ctx());
                workspace.refresh_scan(ui.ctx());
                status_row(workspace, ui, 0);
            },
            Workspace::empty(),
        );
    let ctx = view.ctx.clone();
    let workspace = view.state_mut();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    workspace.scanner.options.regions = scanna::Page::BOOK_SPREAD.to_vec();
    workspace.operation_details = Some(Status::message("Earlier report"));
    let request = scanna::PageCopies::new(folder.path(), scanna::ExportFormat::Tiff).unwrap();
    workspace.scan_with_copies(request, true, &ctx);
    assert!(workspace.active_page_copies().unwrap().is_empty());
    let wait = |workspace: &Workspace| {
        assert!(
            workspace
                .active_scan()
                .unwrap()
                .wait_timeout(std::time::Duration::from_secs(8))
                .unwrap()
        );
    };
    wait(workspace);
    view.step();
    let label = view.get_by_label("Scanning  ·  1 side received  ·  2 copies saved");
    let link = view.get_by_label("View copies");
    assert!(
        label.rect().right() + theme::SECTION_SPACE < link.rect().left()
            && link.rect().right() < 880.
    );
    assert!((link.rect().center().y - label.rect().center().y).abs() <= 1.);
    assert!(view.state().scanner.followed_copies().is_none());
    assert_eq!(
        view.state().operation_details.as_ref().unwrap().text,
        "Earlier report"
    );
    view.event(egui::Event::Key {
        key: Key::D,
        physical_key: Some(Key::D),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND | Modifiers::CTRL | Modifiers::SHIFT,
    });
    view.step();
    let workspace = view.state_mut();
    let first = workspace.scanner.followed_copies().unwrap().to_vec();
    assert_eq!(first.len(), 2);
    assert!(first.iter().all(|path| path.is_file()));
    workspace.selected_export = 1;
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(
        &*workspace.operation_details.as_ref().unwrap().files,
        &first
    );
    assert_eq!(workspace.selected_export, 1);
    workspace.run_scan(false, &ctx);
    wait(workspace);
    view.step();
    let workspace = view.state_mut();
    let all = workspace.scanner.followed_copies().unwrap().to_vec();
    assert_eq!(all.len(), 4);
    assert!(all.starts_with(&first));
    assert_eq!(workspace.selected_export, 1);
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(workspace.saved_files(), &all);
    assert_eq!(workspace.selected_export, 1);
    workspace.end_series(&ctx);
    let next = scanna::PageCopies::new(folder.path(), scanna::ExportFormat::Tiff).unwrap();
    workspace.scan_with_copies(next, false, &ctx);
    wait(workspace);
    view.step();
    assert!(view.state().scanner.followed_copies().is_none());
    assert_eq!(
        &*view.state().operation_details.as_ref().unwrap().files,
        &all
    );
    view.get_by_label("View copies").click();
    view.step();
    view.step();
    assert_eq!(view.state().scanner.followed_copies().unwrap().len(), 2);
    assert_eq!(view.state().selected_export, 0);
    let workspace = view.state_mut();
    workspace.finish_pending_for_test(&ctx);
    assert!(workspace.active_page_copies().is_none());
    workspace.run_scan(false, &ctx);
    assert!(workspace.active_page_copies().is_none());
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(folder.path().read_dir().unwrap().count(), 2);
}

#[test]
fn incoming_paths_leave_the_current_file_selected() {
    use egui_kittest::kittest::Queryable;
    for scale in [1., 1.25, 1.5, 2.] {
        let mut view = egui_kittest::Harness::builder()
            .with_size([MIN_TOOL_WIDTH, FILE_REPORT_SIZE[1]])
            .with_pixels_per_point(scale)
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, (files, selected): &mut (Vec<std::path::PathBuf>, usize)| {
                    saved::during_capture(ui, files, selected);
                },
                (Vec::new(), 0),
            );
        view.get_by_label_contains("unencrypted");
        view.get_by_label("Waiting for the first image to be saved.");
        assert!(view.query_by_label("Copy path").is_none());
        view.state_mut().0.push("Series/A.png".into());
        view.run();
        view.get_by_label("Series/A.png");
        view.state_mut().0.push("Series/B.png".into());
        view.key_press(egui::Key::End);
        view.run();
        view.get_by_label("2 of 2");
        view.state_mut().0.push("Series/C.png".into());
        view.run();
        view.get_by_label("2 of 3");
        view.get_by_label("Series/B.png");
        view.get_by_label("Copy path");
        assert_eq!(view.state().1, 1);
    }
}

#[test]
fn a_bed_preview_does_not_contribute_a_physical_side() {
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    workspace.run_scan(true, &context);
    let transfer = workspace.active_scan().unwrap().clone();
    assert!(
        transfer
            .wait_timeout(std::time::Duration::from_secs(8))
            .unwrap()
    );
    assert_eq!(transfer.received(), 0);
    assert_eq!(
        Status::scan_progress(&transfer, "Scanning preview"),
        "Scanning preview"
    );
    workspace.finish_pending_for_test(&context);
    assert!(workspace.document().pages().is_empty());
    assert!(workspace.scanner.preview.is_some());
}

#[test]
fn edits_keep_the_last_report_and_a_new_export_does_not_replace_an_open_one() {
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    let first = Status {
        files: vec!["North/Sheet.pdf".into(), "West/Sheet.pdf".into()].into(),
        success: true,
        ..Status::message("Saved 2 files.")
    };
    workspace.last_export = Some(first);
    workspace.status = Status::message("Rotated one page");
    open_details(&mut workspace, &context);
    workspace.selected_export = 1;
    workspace.status = Status {
        files: vec!["South/Sheet.pdf".into()].into(),
        success: true,
        ..Status::message("Saved South/Sheet.pdf")
    };
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "Saved 2 files."
    );
    open_details(&mut workspace, &context);
    assert_eq!(workspace.selected_export, 0);
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().files,
        workspace.status.files
    );
}

#[test]
fn a_long_file_list_accepts_pointer_and_keyboard_and_copies_only_committed_paths() {
    use egui::{Key, Modifiers, OutputCommand};
    use egui_kittest::kittest::Queryable;
    let files = (1..=240)
        .map(|id| format!("Group {id}/Scan {id:02}.pdf"))
        .collect::<Vec<_>>();
    let report = Status {
        files: files.iter().map(std::path::PathBuf::from).collect(),
        destination: Some("Blocked/Scan 01.pdf".into()),
        ..Status::failure("Batch stopped.", &scanna::DocumentError::InvalidDestination)
    };
    let mut view = egui_kittest::Harness::builder()
        .with_size([MIN_TOOL_WIDTH, FILE_REPORT_SIZE[1]])
        .with_context_setup(theme::configure)
        .with_pixels_per_point(1.5)
        .build_ui_state(|ui, selected| details(ui, &report, selected), 0);
    view.run();
    view.get_by_label("Blocked/Scan 01.pdf");
    view.get_by_label_contains("Scan 02.pdf").click();
    view.run();
    assert_eq!(*view.state(), 1);
    for (key, index) in [
        (Key::End, 239),
        (Key::ArrowDown, 239),
        (Key::ArrowUp, 238),
        (Key::Home, 0),
        (Key::ArrowUp, 0),
        (Key::ArrowDown, 1),
    ] {
        view.key_press(key);
        view.run();
        assert_eq!(*view.state(), index);
        view.get_by_label(&files[index]);
    }
    for (key, expected) in [(Key::P, files[1].clone()), (Key::C, files.join("\n"))] {
        view.event(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::ALT,
        });
        view.step();
        assert!(
            view.output()
                .platform_output
                .commands
                .iter()
                .any(|cmd| matches!(cmd, OutputCommand::CopyText(text) if text == &expected))
        );
    }
}
