use crate::{
    document::{ExportFormat, ImportBatch, Page, PaperFormat},
    scanner::{Acquisition, Control, Scanner, Source, Values},
};
use eframe::egui;
use image::{DynamicImage, GenericImageView, Rgb, RgbImage};

use super::Workspace;

mod airscan;
mod areas;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod lookup;
mod placement;
mod series;

fn scan_result(width: u32, height: u32) -> Acquisition {
    let pixels = RgbImage::from_fn(width, height, |x, y| Rgb([x as u8, y as u8, 0]));
    let page = Page::from_image(DynamicImage::ImageRgb8(pixels), "Scanner test".into()).unwrap();
    Acquisition {
        batch: ImportBatch {
            pages: vec![page],
            failures: Vec::new(),
        },
        canceled: false,
        issue: None,
    }
}

fn mixed_result() -> Acquisition {
    let mut report = scan_result(80, 60);
    for side in 2..=8 {
        let page = if matches!(side, 2 | 3 | 5 | 6) {
            Page::from_image(
                image::GrayImage::from_pixel(80, 60, image::Luma([255])).into(),
                format!("Blank {side}"),
            )
            .unwrap()
        } else {
            scan_result(80 + side, 60).batch.pages.pop().unwrap()
        };
        report.batch.pages.push(page);
    }
    report
}

impl Workspace {
    pub(in crate::desktop) fn receive_mixed_stack(&mut self, ctx: &egui::Context) {
        self.finished_scan(false, Ok(mixed_result()), ctx);
    }

    pub(in crate::desktop) fn receive_test_scan(&mut self, ctx: &egui::Context) {
        self.finished_scan(false, Ok(scan_result(80, 60)), ctx);
    }
}

fn flatbed() -> Workspace {
    let mut workspace = Workspace::empty();
    workspace.scanner.select_device(Scanner {
        id: "test".into(),
        label: "Test scanner".into(),
    });
    workspace.found_sources(Ok(vec![Source {
        id: "bed".into(),
        label: "Flatbed".into(),
        feeder: false,
        duplex: false,
        resolution: Some(Control {
            current: 192,
            values: Values::List(vec![96, 192]),
        }),
        color: None,
        brightness: None,
        contrast: None,
    }]));
    workspace
}

#[test]
fn bed_crop_survives_overview_refresh_and_applies_to_the_high_resolution_export() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.set_paper_format(PaperFormat::A5);
    workspace.finished_scan(true, Ok(scan_result(80, 60)), &ctx);
    assert!(workspace.document.pages().is_empty());
    workspace.set_crop([0.25, 0.0, 0.75, 0.5]);
    workspace.scan_settings_changed();
    assert!(workspace.scanner.refresh_at.is_some());
    workspace.finished_scan(true, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(workspace.scanner.crop, [0.25, 0.0, 0.75, 0.5]);

    workspace.finished_scan(false, Ok(scan_result(160, 120)), &ctx);
    assert!(!workspace.show_scan_preview);
    assert_eq!(workspace.paper_format(), PaperFormat::A5);
    let page = workspace.document.page().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("crop.png");
    ExportFormat::Png
        .write(std::slice::from_ref(page), &path)
        .unwrap();
    let output = image::open(path).unwrap();
    assert_eq!(output.dimensions(), (80, 60));
    assert_eq!(output.get_pixel(0, 0).0, [40, 0, 0, 255]);

    workspace.set_crop([0.0, 0.0, 1.0, 1.0]);
    assert_eq!(workspace.document.page().unwrap().dimensions(), [160, 120]);
    workspace.show_scanner_preview(true);
    assert_eq!(workspace.scanner.crop, [0.25, 0.0, 0.75, 0.5]);
    workspace.select(0, &ctx);
    assert!(!workspace.show_scan_preview);
}

#[test]
fn canceled_preview_and_source_changes_preserve_only_valid_bed_images() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.finished_scan(true, Ok(scan_result(64, 32)), &ctx);
    let confirmed = workspace.scanner.preview_texture().unwrap().id();
    let mut canceled = scan_result(32, 16);
    canceled.canceled = true;
    workspace.finished_scan(true, Ok(canceled), &ctx);
    assert_eq!(workspace.scanner.preview_texture().unwrap().id(), confirmed);
    assert!(workspace.document.pages().is_empty());
    workspace.scanner.sources[0].feeder = true;
    workspace.scan_settings_changed();
    assert!(workspace.scanner.refresh_at.is_none());
    workspace.select_source(0);
    assert!(workspace.scanner.preview_texture().is_none());
    assert_eq!(workspace.scanner.crop, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn flatbed_series_waits_after_each_page_and_preserves_its_framing() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.set_paper_format(PaperFormat::A5);
    workspace.set_crop([0.25, 0.0, 0.75, 0.5]);
    assert!(workspace.scanner.begin_series());
    workspace.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(workspace.scanner.series_pages(), Some(1));
    assert!(workspace.worker.is_none());
    assert!(workspace.scanner.refresh_at.is_none());

    workspace.show_scanner_preview(true);
    workspace.set_paper_format(PaperFormat::Original);
    workspace.scanner.settings[0] = Some(96);
    assert_eq!(
        workspace.scanner.request(false).unwrap().resolution,
        Some(192)
    );
    assert!(workspace.scanner.request(true).is_none());
    workspace.finished_scan(false, Ok(scan_result(160, 120)), &ctx);
    let second = workspace.document.page().unwrap();
    assert_eq!(second.paper_format(), PaperFormat::A5);
    assert_eq!(second.dimensions(), [80, 60]);
    assert_eq!(workspace.scanner.series_pages(), Some(2));

    workspace.finish_series();
    assert_eq!(workspace.scanner.series_pages(), None);
    assert_eq!(workspace.document.pages().len(), 2);
}

#[test]
fn canceling_a_series_keeps_finished_pages_and_releases_the_settings() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    let device = Scanner::sample();
    let sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.found_sources(Ok(sources));
    assert!(workspace.scanner.begin_series());
    workspace.finished_scan(false, Ok(scan_result(32, 24)), &ctx);
    workspace.run_scan(false, &ctx);
    let transfer = workspace.scanner.transfer.as_ref().unwrap().clone();
    assert!(
        transfer
            .wait_timeout(std::time::Duration::from_secs(8))
            .unwrap()
    );
    assert_eq!(transfer.received(), 1);
    // A late stop between delivery and the next frame still ends the series.
    workspace.cancel_scan();
    assert!(transfer.cancellation_requested());
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(workspace.scanner.series_pages(), None);
    assert_eq!(workspace.document.pages().len(), 2);
    assert!(workspace.scanner.transfer.is_none());
    assert!(workspace.scanner.can_start_series());

    workspace.scanner.sources[0].feeder = true;
    assert!(!workspace.scanner.begin_series());
}

#[test]
fn closing_from_the_title_or_shortcut_keeps_all_tools_live() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    workspace.preferences.visible = true;
    workspace.open_group(&ctx);
    workspace.request_close(&ctx);
    assert!(workspace.close_dialog && !workspace.allow_close);
    assert!(workspace.preferences.visible && workspace.edits.group_target.is_some());
    workspace.rotate(true, &ctx);
    assert_eq!(workspace.document.page().unwrap().dimensions(), [60, 80]);
}

#[test]
fn failed_exports_keep_dirty_pages_and_explain_how_to_retry() {
    use crate::desktop::worker::Outcome;
    use scanna::DocumentError;
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.receive_test_scan(&ctx);
    workspace.finish(
        Outcome::Exported(Err(DocumentError::RecognitionUnavailable)),
        &ctx,
    );
    assert!(workspace.status.text.contains("1 page still open"));
    assert!(workspace.status.guidance.contains("Protect PDF"));
    assert_eq!(workspace.document.pages().len(), 1);
    assert!(workspace.dirty && !workspace.status.success);
    workspace.receive_test_scan(&ctx);
    workspace.finish(
        Outcome::BatchExport(Err(scanna::BatchFailure {
            committed: Default::default(),
            destination: None,
            reason: DocumentError::InvalidDestination,
        })),
        &ctx,
    );
    assert!(workspace.status.text.contains("2 pages still open"));
    assert!(workspace.status.guidance.contains("folder"));
    assert_eq!(workspace.document.pages().len(), 2);
    assert!(workspace.dirty && !workspace.status.success);
    workspace.request_close(&ctx);
    assert!(workspace.close_dialog && !workspace.allow_close);
}

#[test]
fn an_export_snapshot_cannot_clear_newer_unsaved_edits() {
    use crate::desktop::worker::Outcome;
    let ctx = egui::Context::default();
    let mut w = flatbed();
    w.finished_scan(false, Ok(scan_result(64, 64)), &ctx);
    let initial = w.output_pages();
    w.rotate(true, &ctx);
    w.finish(
        Outcome::Exported(Ok(("before.pdf".into(), Some(initial)))),
        &ctx,
    );
    assert!(w.dirty);
    w.finish(Outcome::Exported(Ok(("text.txt".into(), None))), &ctx);
    assert!(w.dirty);
    w.finish(
        Outcome::Exported(Ok(("after.pdf".into(), Some(w.output_pages())))),
        &ctx,
    );
    assert!(!w.dirty);
}

#[test]
fn filing_a_subset_preserves_the_close_guard_until_the_whole_document_is_saved() {
    use crate::desktop::worker::Outcome;
    let context = egui::Context::default();
    let mut workspace = flatbed();
    workspace.finished_scan(false, Ok(scan_result(64, 64)), &context);
    workspace.finished_scan(false, Ok(scan_result(72, 64)), &context);
    let initial = workspace.output_pages();
    let complete = |pages| Outcome::BatchExport(Ok((vec!["archive.pdf".into()], Some(pages))));
    workspace.finish(complete(vec![initial[0].clone()]), &context);
    assert!(workspace.dirty);
    workspace.rotate(true, &context);
    workspace.finish(complete(initial), &context);
    assert!(workspace.dirty);
    workspace.finish(complete(workspace.output_pages()), &context);
    assert!(!workspace.dirty);
    workspace.rotate(true, &context);
    assert!(workspace.dirty);
}

#[test]
fn interrupted_rescan_does_not_replace_the_next_page() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    w.finished_scan(false, Ok(scan_result(60, 40)), &ctx);
    assert!(w.prepare_placement(super::Placement::Replace));
    w.finished_scan(
        false,
        Err(crate::scanner::ScannerError::SourceMissing),
        &ctx,
    );
    w.finished_scan(false, Ok(scan_result(72, 40)), &ctx);
    assert_eq!(w.document.pages().len(), 2);
    assert_eq!(w.document.pages()[0].dimensions(), [60, 40]);
}

#[test]
fn a_timed_series_exports_the_final_order_without_removed_or_unrelated_pages() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    let dir = tempfile::tempdir().unwrap();
    w.finished_scan(false, Ok(scan_result(20, 40)), &ctx);
    w.scanner.options.interval_seconds = 3;
    w.scanner.options.output = scanna::OutputPlan {
        directory: dir.path().to_owned(),
        template: "Book".into(),
        automatic: true,
    };
    w.scanner.options.format = ExportFormat::Tiff;
    assert!(w.scanner.begin_series());
    for width in [24, 28, 32] {
        w.finished_scan(false, Ok(scan_result(width, 40)), &ctx);
        assert!(w.scanner.countdown().is_some());
    }
    w.select(2, &ctx);
    w.remove(&ctx);
    w.select(2, &ctx);
    w.rotate(true, &ctx);
    w.move_selected(scanna::PageMove::Earlier, &ctx);
    w.end_series(&ctx);
    assert!(w.scanner.countdown().is_none());
    let mut worker = w.worker.take().unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        if let Some(result) = worker.poll() {
            w.finish(result, &ctx);
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(w.status.success, "{:?}", w.status.details);
    let output = ImportBatch::from_paths(vec![dir.path().join("Book.tiff")]);
    let sizes: Vec<_> = output.pages.iter().map(Page::dimensions).collect();
    assert_eq!(sizes, [[40, 32], [24, 40]]);
}

#[test]
fn the_flatbed_stops_after_two_spreads_and_files_all_four_pages() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    let dir = tempfile::tempdir().unwrap();
    w.finished_scan(false, Ok(scan_result(12, 12)), &ctx);
    w.scanner.options.output = scanna::OutputPlan {
        directory: dir.path().to_owned(),
        template: "Spreads".into(),
        automatic: true,
    };
    w.scanner.options.format = ExportFormat::Tiff;
    w.scanner.options.regions = vec![[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
    assert!(w.configure_flatbed_series(5, std::num::NonZeroU32::new(2)));
    assert!(w.scanner.begin_series());
    assert!(!w.configure_flatbed_series(0, None));
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(w.series().unwrap().captures(), 1);
    assert_eq!(w.series_pages(), Some(2));
    assert!(w.worker.is_none());
    w.scanner.toggle_timer(&ctx);
    assert!(w.scanner.timer_paused());
    w.finished_scan(false, Ok(scan_result(100, 60)), &ctx);
    assert!(w.series().is_none());
    assert_eq!(w.document.pages().len(), 5);
    let mut worker = w.worker.take().unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        if let Some(result) = worker.poll() {
            w.finish(result, &ctx);
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(w.status.success, "{:?}", w.status.details);
    let output = ImportBatch::from_paths(vec![dir.path().join("Spreads.tiff")]);
    let sizes: Vec<_> = output.pages.iter().map(Page::dimensions).collect();
    assert_eq!(sizes, [[40, 60], [40, 60], [50, 60], [50, 60]]);
}

#[test]
fn a_stopped_feeder_keeps_the_frozen_regions_and_reports_logical_pages() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    w.scanner.sources[0].feeder = true;
    w.scanner.options.regions = vec![[0., 0., 0.25, 1.], [0.75, 0., 1., 1.]];
    w.scanner.options.group = "Receipts".into();
    assert!(w.scanner.begin_feeder());
    w.finished_scan(false, Ok(scan_result(12, 8)), &ctx);
    assert_eq!(w.scanner.series_pages(), Some(2));
    w.scanner.options.regions.clear();
    w.scanner.options.group = "Other profile".into();
    let mut partial = scan_result(20, 10);
    partial.issue = Some(scanna::ScannerError::Interrupted);
    w.finished_scan(false, Ok(partial), &ctx);
    let pages = w.document.pages();
    assert_eq!(pages.len(), 4);
    assert!(pages.iter().all(|page| page.group() == Some("Receipts")));
    assert_eq!(pages[2].dimensions(), [5, 10]);
    assert_eq!(pages[3].dimensions(), [5, 10]);
    assert_eq!(pages[3].render().unwrap().get_pixel(0, 0).0[0], 15);
    assert!(w.status.text.contains("Kept 2 pages"), "{}", w.status.text);
    assert!(w.status.guidance.contains("feeder"));
    assert!(w.status.details[0].contains("interrupted"));
    assert!(!w.status.success);
    assert!(w.scanner.series.is_none());
    assert!(w.scanner.countdown().is_none());
    assert!(w.worker.is_none());
    assert!(w.dirty);
}

#[test]
fn an_interrupted_scan_reports_the_number_of_retained_regions() {
    let ctx = egui::Context::default();
    for canceled in [true, false] {
        let mut w = flatbed();
        w.scanner.options.regions = vec![[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
        let mut partial = scan_result(20, 10);
        partial.canceled = canceled;
        if !canceled {
            partial.issue = Some(scanna::ScannerError::Interrupted);
        }
        w.finished_scan(false, Ok(partial), &ctx);
        assert_eq!(w.document.pages().len(), 2);
        assert!(w.status.text.contains("Kept 2 pages"), "{}", w.status.text);
        assert_eq!(w.status.details.is_empty(), canceled);
        assert!(!w.status.success);
    }
}

#[test]
fn an_interrupted_feeder_keeps_completed_pages_without_starting_another_batch() {
    let context = egui::Context::default();
    let mut workspace = flatbed();
    workspace.scanner.sources[0].feeder = true;
    workspace.scanner.options.batch.feeder_limit = 3;
    assert!(workspace.scanner.begin_feeder());
    workspace.finished_scan(false, Ok(scan_result(12, 10)), &context);
    assert!(workspace.scanner.countdown().is_some());
    let mut partial = scan_result(20, 15);
    partial.issue = Some(scanna::ScannerError::Interrupted);
    workspace.finished_scan(false, Ok(partial), &context);
    assert!(workspace.scanner.series.is_none());
    assert!(workspace.scanner.countdown().is_none());
    assert!(workspace.worker.is_none());
    assert!(workspace.status.text.contains("Kept 1"));
    assert!(!workspace.status.success);
    assert_eq!(
        workspace
            .document
            .pages()
            .iter()
            .map(Page::dimensions)
            .collect::<Vec<_>>(),
        [[12, 10], [20, 15]]
    );
}

#[test]
fn empty_feeder_retries_without_advancing_or_reexporting_completed_batches() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    w.scanner.sources[0].feeder = true;
    w.scanner.options.batch.feeder_limit = 2;
    assert!(w.scanner.begin_feeder());
    w.finished_scan(false, Err(scanna::ScannerError::FeederEmpty), &ctx);
    assert_eq!(w.scanner.feeder_batches(), Some(0));
    assert!(w.scanner.countdown().is_some());
    w.finished_scan(false, Ok(scan_result(12, 10)), &ctx);
    assert_eq!(w.scanner.feeder_batches(), Some(1));
    let mut empty = scan_result(12, 10);
    empty.batch.pages.clear();
    w.scanner.toggle_timer(&ctx);
    w.finished_scan(false, Ok(empty), &ctx);
    assert_eq!(w.scanner.feeder_batches(), Some(1));
    assert!(w.scanner.timer_paused());
    w.scanner.toggle_timer(&ctx);
    let mut empty = scan_result(12, 10);
    empty.batch.pages.clear();
    empty.issue = Some(scanna::ScannerError::FeederEmpty);
    w.finished_scan(false, Ok(empty), &ctx);
    assert_eq!(w.scanner.feeder_batches(), Some(1));
    w.finished_scan(false, Ok(scan_result(20, 30)), &ctx);
    assert!(w.scanner.feeder_batches().is_none());
    assert!(w.scanner.countdown().is_none());
    assert_eq!(w.document.pages().len(), 2);
    assert!(w.scanner.begin_feeder());
    w.finished_scan(false, Err(scanna::ScannerError::FeederEmpty), &ctx);
    w.cancel_scan();
    assert!(w.scanner.countdown().is_none());
    assert_eq!(w.document.pages().len(), 2);
}

#[test]
fn print_submission_never_starts_with_a_missing_or_rejecting_queue() {
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    workspace.receive_test_scan(&context);
    let queue = |name: &str, state| scanna::PrintQueue {
        printer: scanna::Printer {
            name: name.into(),
            is_default: true,
        },
        state,
        jobs: None,
    };
    workspace.found_printers(Ok(vec![queue("Private", scanna::QueueState::Rejecting)]));
    workspace.run_print(&context);
    assert!(workspace.worker.is_none());
    assert!(workspace.status.text.contains("not accepting jobs"));
    workspace.found_printers(Ok(vec![queue("Different", scanna::QueueState::Idle)]));
    workspace.run_print(&context);
    assert!(workspace.worker.is_none());
    assert!(workspace.status.text.contains("Select a printer"));
    assert_eq!(workspace.document.pages().len(), 1);
}

#[test]
fn a_saved_duplex_limit_survives_repeated_batches_and_resets_on_the_flatbed() {
    let mut workspace = Workspace::empty();
    let sample = Scanner::sample();
    let sources = crate::scanner::sources(&sample).unwrap();
    workspace.scanner.select_device(sample);
    workspace.found_sources(Ok(sources));
    workspace.select_source(2);
    workspace.scanner.page_limit = 2;
    let profile = workspace.scanner.profile();
    assert!(profile.valid());
    workspace.select_source(0);
    assert_eq!(workspace.scanner.request(false).unwrap().page_limit, None);
    workspace.preferences.pending = Some(profile);
    workspace.restore_profile();
    assert!(workspace.scanner.begin_feeder());
    assert_eq!(
        workspace.scanner.request(false).unwrap().page_limit,
        Some(2)
    );
    workspace.scanner.end_series();
    workspace.select_source(0);
    assert_eq!(workspace.scanner.request(true).unwrap().page_limit, None);
}

#[test]
fn the_profile_worker_selects_only_verified_ocr_models() {
    use std::time::{Duration, Instant};

    let mut workspace = flatbed();
    let ctx = egui::Context::default();
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("test.json");
    let assets =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/scanna/assets/ocr");
    let load = |workspace: &mut Workspace, install| {
        workspace.start(
            super::Operation::OcrPack {
                config: Some(config.clone()),
                install,
            },
            &ctx,
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut worker = workspace.worker.take().unwrap();
        loop {
            if let Some(result) = worker.poll() {
                workspace.finish(result, &ctx);
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    load(
        &mut workspace,
        Some([
            assets.join("text-detection.onnx"),
            assets.join("text-recognition.onnx"),
        ]),
    );
    let selected = workspace.scanner.options.export.recognition.clone();
    assert_eq!(selected.provider, scanna::OcrProvider::Pack);
    assert!(workspace.status.success);
    assert!(workspace.analysis.result.contains("verified"));
    workspace.scanner.options.export.recognition = Default::default();
    load(&mut workspace, None);
    assert_eq!(workspace.scanner.options.export.recognition, selected);
    let active = scanna::OcrPack::directory_for(&config).join("current.json");
    std::fs::write(active, b"not JSON").unwrap();
    load(&mut workspace, None);
    assert!(!workspace.status.success);
    assert_eq!(workspace.scanner.options.export.recognition, selected);
}

#[test]
fn a_partial_export_keeps_the_close_guard_and_does_not_claim_one_common_folder() {
    use crate::desktop::worker::Outcome;
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.receive_test_scan(&ctx);
    let paths = vec![std::path::PathBuf::from("East/1.pdf"), "West/1.pdf".into()];
    let blocked = std::path::PathBuf::from("North/1.pdf");
    workspace.finish(
        Outcome::BatchExport(Err(scanna::BatchFailure {
            committed: paths.clone().into(),
            destination: Some(blocked.clone()),
            reason: scanna::DocumentError::InvalidDestination,
        })),
        &ctx,
    );
    assert!(workspace.dirty && !workspace.status.success);
    assert_eq!(workspace.saved_files(), paths);
    assert_eq!(workspace.status.destination, Some(blocked));
    assert!(workspace.status.text.contains("after saving 2 files"));
    workspace.rotate(true, &ctx);
    assert_eq!(workspace.saved_files(), paths);
    workspace.finish(Outcome::BatchExport(Ok((paths.clone(), None))), &ctx);
    assert!(workspace.dirty && workspace.status.success);
    assert_eq!(workspace.status.text, "Saved 2 files.");
    assert_eq!(workspace.saved_files(), paths);
}
