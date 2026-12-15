use super::{ExportFormat, ImportBatch, Page, Workspace, flatbed, scan_result};
use crate::scanner::ScannerError;
use eframe::egui;
use scanna::DocumentError;

fn series() -> Workspace {
    let mut w = flatbed();
    w.scanner.options.interval_seconds = 5;
    w.scanner.options.group = "Book".into();
    w.scanner.options.regions = vec![[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
    w
}

#[test]
fn skipping_blank_backs_preserves_the_fronts_and_both_areas_for_undo() {
    let ctx = egui::Context::default();
    let mut w = series();
    w.scanner.sources[0].feeder = true;
    w.scanner.sources[0].duplex = true;
    assert!(w.set_skip_blank_backs(true));
    assert!(w.scanner.begin_feeder());
    assert!(!w.set_skip_blank_backs(false));
    w.receive_mixed_stack(&ctx);
    assert_eq!(w.scanner.feeder_batches(), Some(1));
    assert_eq!(w.series_pages(), Some(12));
    assert!(
        w.status.text.contains("Skipped 2 blank backs."),
        "{}",
        w.status.text
    );
    assert!(
        w.document
            .pages()
            .iter()
            .all(|page| page.group() == Some("Book"))
    );
    assert!(
        w.document
            .pages()
            .iter()
            .filter(|p| p.source_is_blank())
            .map(Page::name)
            .all(|s| s.contains("Blank 3") || s.contains("Blank 5"))
    );
    w.undo(&ctx);
    assert_eq!(w.series_pages(), Some(16));
    assert_eq!(
        w.document
            .pages()
            .iter()
            .filter(|p| p.source_is_blank())
            .count(),
        8
    );
    w.redo(&ctx);
    assert_eq!(w.series_pages(), Some(12));
    assert_eq!(w.scanner.feeder_batches(), Some(1));
    w.receive_mixed_stack(&ctx);
    assert_eq!(w.series_pages(), Some(24));
    assert_eq!(w.scanner.feeder_batches(), Some(2));
    w.undo(&ctx);
    assert_eq!(w.series_pages(), Some(28));
    w.undo(&ctx);
    assert_eq!(w.series_pages(), Some(12));
}

#[test]
fn interrupted_scans_and_invalid_frames_keep_all_blank_backs() {
    for interrupted in [true, false] {
        let ctx = egui::Context::default();
        let mut w = series();
        w.scanner.sources[0].feeder = true;
        w.scanner.sources[0].duplex = true;
        assert!(w.set_skip_blank_backs(true));
        let mut report = super::mixed_result();
        if interrupted {
            report.issue = Some(ScannerError::Interrupted);
        } else {
            w.scanner.options.regions = vec![[0., 0., 0., 1.]];
        }
        w.finished_scan(false, Ok(report), &ctx);
        assert!(!w.status.success, "{}", w.status.text);
        assert_eq!(w.document.pages().len(), if interrupted { 16 } else { 8 });
        assert_eq!(w.edits.history.len(), 1);
    }
}

#[test]
fn edits_change_the_page_total_without_advancing_or_resuming_the_timer() {
    let ctx = egui::Context::default();
    let mut w = series();
    w.add_batch(scan_result(12, 8).batch, &ctx);
    assert!(w.scanner.begin_series());
    for width in [80, 90] {
        w.finished_scan(false, Ok(scan_result(width, 60)), &ctx);
    }
    w.scanner.toggle_timer(&ctx);
    let remaining = w.scanner.countdown();
    assert_eq!(w.series_pages(), Some(4));
    w.select(0, &ctx);
    w.remove(&ctx);
    assert_eq!(w.series_pages(), Some(4));
    w.select(1, &ctx);
    w.remove(&ctx);
    assert_eq!(w.series_pages(), Some(3));
    w.undo(&ctx);
    assert_eq!(w.series_pages(), Some(4));
    w.redo(&ctx);
    assert_eq!(w.series_pages(), Some(3));
    assert_eq!(w.series().unwrap().captures(), 2);
    assert!(w.scanner.timer_paused());
    assert_eq!(w.scanner.countdown(), remaining);
    w.end_series(&ctx);
    assert!(w.status.text.contains("2 scans"), "{}", w.status.text);
    assert!(w.status.text.contains("3 pages"), "{}", w.status.text);
}

#[test]
fn a_partial_transfer_keeps_framed_pages_and_stops_before_auto_save() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    for decoding in [true, false] {
        let mut w = series();
        w.scanner.options.output = scanna::OutputPlan {
            directory: dir.path().to_owned(),
            template: "Book".into(),
            automatic: true,
        };
        w.add_batch(scan_result(20, 10).batch, &ctx);
        assert!(w.scanner.begin_series());
        w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
        w.remove(&ctx);
        let mut partial = scan_result(90, 60);
        if decoding {
            partial.batch.failures.push((
                "Book.tiff".into(),
                DocumentError::Read(std::io::ErrorKind::UnexpectedEof.into()),
            ));
        } else {
            partial.issue = Some(ScannerError::Area);
        }
        w.finished_scan(false, Ok(partial), &ctx);
        assert!(w.series().is_none());
        assert!(w.scanner.countdown().is_none());
        assert!(w.worker.is_none());
        assert!(w.dirty && !w.status.success);
        assert!(!w.status.details.is_empty());
        assert!(w.status.text.contains("Kept 2 pages"), "{}", w.status.text);
        assert!(w.status.text.contains("3 in series"), "{}", w.status.text);
        let pages = w.document.pages();
        assert_eq!(pages.len(), 4);
        assert!(pages[1..].iter().all(|page| page.group() == Some("Book")));
        assert_eq!(pages[2].dimensions(), [45, 60]);
        assert_eq!(pages[3].dimensions(), [45, 60]);
        w.end_series(&ctx);
        assert!(w.worker.is_none());
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}

#[test]
fn an_empty_feeder_and_an_interruption_preserve_the_next_group_and_earlier_pages() {
    let ctx = egui::Context::default();
    let mut w = series();
    w.scanner.sources[0].feeder = true;
    let id = w.scanner.sources[0].id.clone();
    w.scanner.page_limit = 5;
    assert!(!w.configure_feeder_series("missing", 30, None));
    assert_eq!(w.scanner.options.interval_seconds, 5);
    assert!(w.configure_feeder_series(&id, 60, std::num::NonZeroU32::new(3)));
    assert_eq!(w.scanner.page_limit, 5);
    assert!(w.scanner.begin_feeder());
    assert!(!w.configure_feeder_series(&id, 1, None));
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    w.scanner.begin_group_edit();
    w.scanner
        .apply_group_edit(&crate::desktop::workspace::GroupDraft {
            name: "Appendix".into(),
            ..Default::default()
        });
    w.scanner.group_draft = None;
    w.finished_scan(false, Err(ScannerError::FeederEmpty), &ctx);
    assert_eq!(w.scanner.feeder_batches(), Some(1));
    assert!(w.scanner.timer_paused());
    let mut partial = scan_result(90, 60);
    partial.issue = Some(ScannerError::Interrupted);
    w.finished_scan(false, Ok(partial), &ctx);
    assert!(w.series().is_none());
    assert_eq!(w.scanner.options.group, "Book");
    assert!(w.document.pages().iter().map(Page::group).eq([
        Some("Book"),
        Some("Book"),
        Some("Appendix"),
        Some("Appendix")
    ]));
    assert!(!w.status.success);
    assert!(w.worker.is_none());
}

#[test]
fn a_group_change_files_every_spread_in_its_original_capture_order() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    let mut w = series();
    w.scanner.options.output = scanna::OutputPlan {
        directory: dir.path().to_owned(),
        template: "{group}".into(),
        automatic: true,
    };
    w.scanner.options.batch.per_group = true;
    w.scanner.options.format = ExportFormat::Tiff;
    assert!(w.scanner.begin_series());
    for (width, group) in [(80, "Book"), (90, "Appendix"), (100, "Book")] {
        w.scanner
            .apply_group_edit(&crate::desktop::workspace::GroupDraft {
                name: group.into(),
                ..Default::default()
            });
        w.finished_scan(false, Ok(scan_result(width, 60)), &ctx);
    }
    w.end_series(&ctx);
    w.finish_pending_for_test(&ctx);
    assert!(w.status.success, "{:?}", w.status.details);
    assert_eq!(dir.path().read_dir().unwrap().count(), 2);
    for (name, widths) in [
        ("Book.tiff", &[40, 40, 50, 50][..]),
        ("Appendix.tiff", &[45, 45][..]),
    ] {
        let pages = ImportBatch::from_paths(vec![dir.path().join(name)]);
        assert!(pages.failures.is_empty());
        assert!(
            pages
                .pages
                .iter()
                .map(Page::dimensions)
                .eq(widths.iter().map(|&width| [width, 60]))
        );
    }
}

#[test]
fn cleanup_failure_prevents_saving_unprocessed_pages_with_the_series() {
    let ctx = egui::Context::default();
    let mut w = series();
    assert!(w.scanner.begin_series());
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    w.edits.after_scan = true;
    w.finish_adjustments(Err(DocumentError::InvalidProcessing), &ctx);
    assert!(w.series().is_none());
    assert_eq!(w.document.pages().len(), 2);
    assert!(w.dirty && !w.status.success);
    assert!(w.worker.is_none());
}

#[test]
fn a_copy_failure_stops_the_timer_and_automatic_export_without_losing_areas() {
    let mut w = series();
    let folder = tempfile::tempdir().unwrap();
    w.scanner.options.output = scanna::OutputPlan {
        directory: folder.path().to_owned(),
        template: "Book".into(),
        automatic: true,
    };
    assert!(w.scanner.begin_series());
    let saved = std::path::PathBuf::from("first.png");
    let problem = scanna::BatchFailure {
        reason: DocumentError::InvalidDestination,
        committed: vec![saved.clone()].into(),
        destination: Some("second.png".into()),
    };
    w.finish_with_copies(
        false,
        Ok(scan_result(80, 60)),
        Some(Err(problem)),
        &egui::Context::default(),
    );
    assert!(w.series().is_none() && w.scanner.countdown().is_none());
    assert!(w.worker.is_none());
    assert!(w.dirty && !w.status.success);
    assert_eq!(w.document.pages().len(), 2);
    assert_eq!(w.saved_files(), &[saved]);
    assert_eq!(folder.path().read_dir().unwrap().count(), 0);
    assert!(w.status.text.contains("Page copies stopped"));
    assert_eq!(
        w.status.destination.as_deref(),
        Some(std::path::Path::new("second.png"))
    );
}

#[test]
fn finishing_a_spread_saves_the_last_completed_scan_and_only_the_current_series() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    let mut w = series();
    w.add_batch(scan_result(12, 8).batch, &ctx);
    w.scanner.options.output = scanna::OutputPlan {
        directory: dir.path().to_owned(),
        template: "Final".into(),
        automatic: true,
    };
    w.scanner.options.format = ExportFormat::Tiff;
    assert!(w.scanner.begin_series());
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    let session = w.scanner.series.as_mut().unwrap();
    session.start_transfer();
    session.finish_after_current();
    w.finished_scan(false, Ok(scan_result(100, 60)), &ctx);
    assert!(w.series().is_none());
    w.finish_pending_for_test(&ctx);
    assert!(w.status.success, "{:?}", w.status.details);
    assert_eq!(w.document.pages().len(), 5);
    let output = ImportBatch::from_paths(vec![dir.path().join("Final.tiff")]);
    assert!(output.failures.is_empty());
    assert!(
        output
            .pages
            .iter()
            .map(Page::dimensions)
            .eq([[40, 60], [40, 60], [50, 60], [50, 60]])
    );
}

#[test]
fn finishing_on_an_empty_feeder_neither_counts_nor_repeats_a_batch() {
    let ctx = egui::Context::default();
    for report in [false, true] {
        let mut w = series();
        w.scanner.sources[0].feeder = true;
        assert!(w.scanner.begin_feeder());
        w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
        let session = w.scanner.series.as_mut().unwrap();
        session.start_transfer();
        session.finish_after_current();
        let reply = if report {
            let mut empty = scan_result(10, 10);
            empty.batch.pages.clear();
            empty.issue = Some(ScannerError::FeederEmpty);
            Ok(empty)
        } else {
            Err(ScannerError::FeederEmpty)
        };
        w.finished_scan(false, reply, &ctx);
        assert!(w.series().is_none() && w.scanner.countdown().is_none());
        assert_eq!(w.document.pages().len(), 2);
        assert!(w.status.success);
        assert_eq!(w.status.text, "Series finished. 1 batch  ·  2 pages kept.");
    }
}

#[test]
fn interrupted_final_transfers_preserve_originals_without_filing_them() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    for canceled in [true, false] {
        let mut w = series();
        w.scanner.options.output = scanna::OutputPlan {
            directory: dir.path().to_owned(),
            template: "Final".into(),
            automatic: true,
        };
        assert!(w.scanner.begin_series());
        w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
        let session = w.scanner.series.as_mut().unwrap();
        session.start_transfer();
        session.finish_after_current();
        let mut partial = scan_result(100, 60);
        partial.canceled = canceled;
        if !canceled {
            partial.issue = Some(ScannerError::Interrupted);
        }
        w.finished_scan(false, Ok(partial), &ctx);
        assert!(w.series().is_none() && w.worker.is_none());
        assert!(!w.status.success && w.dirty);
        assert_eq!(w.document.pages().len(), 4);
        assert!(
            w.document
                .pages()
                .iter()
                .all(|page| page.group() == Some("Book"))
        );
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}

#[test]
fn retrying_a_busy_flatbed_does_not_restart_the_countdown() {
    let ctx = egui::Context::default();
    let mut w = series();
    assert!(w.scanner.begin_series());
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    w.finished_scan(false, Err(ScannerError::Busy), &ctx);
    assert!(w.scanner.timer_paused());
    assert_eq!(w.series().unwrap().captures(), 1);
    assert!(!w.status.success && !w.status.details.is_empty());
    w.finished_scan(false, Ok(scan_result(90, 60)), &ctx);
    assert!(w.scanner.timer_paused());
    assert_eq!(
        w.scanner.countdown(),
        Some(std::time::Duration::from_secs(5))
    );
    assert_eq!(w.series().unwrap().captures(), 2);
    assert_eq!(w.series_pages(), Some(4));
    w.scanner.toggle_timer(&ctx);
    assert!(!w.scanner.timer_paused());
}

#[test]
fn the_next_group_edit_blocks_capture_even_when_the_main_window_receives_enter() {
    let ctx = egui::Context::default();
    for timed in [true, false] {
        let mut w = series();
        if !timed {
            w.scanner.options.interval_seconds = 0;
        }
        assert!(w.scanner.begin_series());
        w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
        w.scanner.begin_group_edit();
        w.scanner.group_draft.as_mut().unwrap().name = "Pending".into();
        let remaining = w.scanner.countdown();
        let frame = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |_| w.handle_inputs(&ctx),
        );
        frame.drop_without_applying_deltas();
        w.run_scan(false, &ctx);
        assert!(!w.busy() && w.active_scan().is_none());
        assert_eq!(w.series().unwrap().profile().group, "Book");
        assert_eq!(w.scanner.group_draft.as_ref().unwrap().name, "Pending");
        assert_eq!(w.scanner.timer_paused(), timed);
        assert_eq!(w.scanner.countdown(), remaining);
        assert_eq!(w.series_pages(), Some(2));
    }
}
