use super::{ExportFormat, Page, Workspace, egui, flatbed, scan_result};
use crate::desktop::workspace::Placement;
use std::time::{Duration, Instant};

impl Workspace {
    pub(in crate::desktop) fn finish_pending_for_test(&mut self, ctx: &egui::Context) {
        let deadline = Instant::now() + Duration::from_secs(8);
        while let Some(mut worker) = self.worker.take() {
            loop {
                if let Some(result) = worker.poll() {
                    self.finish(result, ctx);
                    break;
                }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

fn document(ctx: &egui::Context) -> Workspace {
    let mut workspace = flatbed();
    for width in [24, 36, 48] {
        workspace.finished_scan(false, Ok(scan_result(width, 20)), ctx);
    }
    workspace.document.assign_group(&[1], "Receipts");
    workspace.select_indices([1, 2].into(), ctx);
    workspace
}

#[test]
fn inserting_a_stack_can_restore_its_blank_backs_before_undoing_insertion() {
    for cleanup in [true, false] {
        let ctx = egui::Context::default();
        let mut w = document(&ctx);
        w.scanner.sources[0].feeder = true;
        w.scanner.sources[0].duplex = true;
        w.scanner.options.cleanup.mirror = cleanup;
        assert!(w.set_skip_blank_backs(true));
        assert!(w.prepare_placement(Placement::After));
        w.receive_mixed_stack(&ctx);
        w.finish_pending_for_test(&ctx);
        assert_eq!(w.document.pages().len(), 9);
        assert_eq!(w.document.pages()[3].name(), "Blank 3");
        assert!(w.status.text.contains("Skipped 2 blank backs."));
        w.undo(&ctx);
        assert_eq!(w.document.pages().len(), 11);
        assert_eq!(w.document.pages()[3].name(), "Blank 2");
        assert_eq!(w.document.pages()[7].name(), "Blank 6");
        w.undo(&ctx);
        assert_eq!(w.document.pages().len(), 3);
        assert_eq!(w.edits.marked, [1, 2].into());
    }
}

#[test]
fn an_empty_rescan_cannot_erase_the_original_page() {
    let ctx = egui::Context::default();
    let mut workspace = document(&ctx);
    let initial = workspace.document.clone();
    let changes = workspace.edits.history.len();
    let mut report = scan_result(64, 32);
    report.batch.pages[0] = Page::from_image(
        image::DynamicImage::ImageLuma8(image::GrayImage::from_pixel(64, 32, image::Luma([255]))),
        "Blank".into(),
    )
    .unwrap();
    workspace.scanner.options.cleanup.skip_blank = true;
    assert!(workspace.prepare_placement(Placement::Replace));
    workspace.finished_scan(false, Ok(report), &ctx);
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(workspace.document.pages().len(), 3);
    assert!(
        workspace
            .document
            .page()
            .unwrap()
            .same_view(initial.page().unwrap())
    );
    assert_eq!(workspace.edits.history.len(), changes);
    assert_eq!(workspace.edits.marked, [1, 2].into());
    assert!(!workspace.status.success);
}

#[test]
fn automatic_filing_uses_the_group_of_the_replaced_page() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    let mut workspace = document(&ctx);
    workspace.scanner.options.group = "Incoming".into();
    workspace.scanner.options.format = ExportFormat::Tiff;
    workspace.export_format = ExportFormat::Tiff;
    workspace.scanner.options.batch.per_group = true;
    workspace.scanner.options.output = scanna::OutputPlan {
        directory: dir.path().to_owned(),
        template: "{group}".into(),
        automatic: true,
    };
    assert!(workspace.prepare_placement(Placement::Replace));
    workspace.finished_scan(false, Ok(scan_result(72, 36)), &ctx);
    workspace.finish_pending_for_test(&ctx);
    assert!(workspace.status.success, "{:?}", workspace.status.details);
    assert_eq!(workspace.document.page().unwrap().group(), Some("Receipts"));
    assert!(dir.path().join("Receipts.tiff").exists());
    assert!(!dir.path().join("Incoming.tiff").exists());
    assert_eq!(
        image::image_dimensions(dir.path().join("Receipts.tiff")).unwrap(),
        (72, 36)
    );
}

#[test]
fn the_active_region_and_replacement_are_one_edit_even_after_cleanup() {
    let ctx = egui::Context::default();
    let mut workspace = document(&ctx);
    let initial = workspace.document.clone();
    let history = workspace.edits.history.len();
    let areas = vec![[0., 0., 0.25, 1.], [0.25, 0., 1., 1.]];
    workspace.scanner.use_regions(areas.clone(), 1);
    workspace.scanner.options.cleanup.mirror = true;
    assert!(workspace.prepare_placement(Placement::Replace));
    workspace.finished_scan(false, Ok(scan_result(80, 36)), &ctx);
    assert!(
        workspace
            .document
            .page()
            .unwrap()
            .same_view(initial.page().unwrap())
    );
    assert_eq!(workspace.edits.history.len(), history);
    workspace.finish_pending_for_test(&ctx);
    assert!(workspace.status.success, "{:?}", workspace.status.details);
    assert_eq!(workspace.document.pages().len(), 3);
    assert_eq!(workspace.document.page().unwrap().dimensions(), [60, 36]);
    assert_eq!(workspace.document.page().unwrap().group(), Some("Receipts"));
    assert_eq!(workspace.edits.marked, [1, 2].into());
    assert_eq!(workspace.scanner.options.regions, areas);
    assert_eq!(workspace.scanner.region, 1);
    assert_eq!(workspace.edits.history.len(), history + 1);
    workspace.undo(&ctx);
    assert!(
        workspace
            .document
            .page()
            .unwrap()
            .same_view(initial.page().unwrap())
    );
    assert_eq!(workspace.edits.marked, [1, 2].into());
    workspace.redo(&ctx);
    assert_eq!(workspace.document.page().unwrap().dimensions(), [60, 36]);
    assert_eq!(workspace.document.selection(), Some(1));
}

#[test]
fn a_failed_rescan_keeps_the_old_page_and_recovers_the_visible_capture() {
    let ctx = egui::Context::default();
    let mut workspace = document(&ctx);
    let original = workspace.document.page().unwrap().clone();
    workspace
        .scanner
        .use_regions(vec![[0., 0., 0.25, 1.], [0.25, 0., 1., 1.]], 0);
    workspace.scanner.options.cleanup.pixel_crop = Some([40, 0, 20, 20]);
    assert!(workspace.prepare_placement(Placement::Replace));
    workspace.finished_scan(false, Ok(scan_result(80, 36)), &ctx);
    workspace.finish_pending_for_test(&ctx);
    assert!(!workspace.status.success);
    assert_eq!(workspace.document.pages().len(), 4);
    assert!(workspace.document.pages()[1].same_view(&original));
    assert_eq!(workspace.document.pages()[3].dimensions(), [20, 36]);
    assert!(workspace.edits.placement.is_none());
    workspace.undo(&ctx);
    assert_eq!(workspace.document.selection(), Some(1));
    assert_eq!(workspace.edits.marked, [1, 2].into());
    assert!(workspace.document.page().unwrap().same_view(&original));
}

#[test]
fn a_duplex_insertion_keeps_every_face_and_region_in_order() {
    let ctx = egui::Context::default();
    let mut workspace = document(&ctx);
    workspace.scanner.sources[0].feeder = true;
    workspace.scanner.sources[0].duplex = true;
    workspace
        .scanner
        .use_regions(vec![[0., 0., 0.25, 1.], [0.25, 0., 1., 1.]], 1);
    workspace.scanner.options.group = "New scans".into();
    workspace.scanner.options.cleanup.mirror = true;
    assert!(!workspace.prepare_placement(Placement::Replace));
    assert!(workspace.prepare_placement(Placement::After));
    let mut report = scan_result(80, 36);
    report.batch.pages.extend(scan_result(100, 48).batch.pages);
    workspace.finished_scan(false, Ok(report), &ctx);
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(workspace.document.selection(), Some(2));
    assert_eq!(
        workspace
            .document
            .pages()
            .iter()
            .map(Page::dimensions)
            .collect::<Vec<_>>(),
        [
            [24, 20],
            [36, 20],
            [20, 36],
            [60, 36],
            [25, 48],
            [75, 48],
            [48, 20]
        ]
    );
    assert_eq!(workspace.document.collect_pages(Some("New scans")).len(), 4);
    workspace.undo(&ctx);
    assert_eq!(workspace.edits.marked, [1, 2].into());
    assert_eq!(workspace.document.pages().len(), 3);
}

#[test]
fn cancel_or_a_change_to_the_target_only_appends_completed_pages() {
    let ctx = egui::Context::default();
    for canceled in [true, false] {
        let mut workspace = document(&ctx);
        assert!(workspace.prepare_placement(Placement::Replace));
        let mut report = scan_result(80, 36);
        report.canceled = canceled;
        if !canceled {
            workspace.document.assign_group(&[1], "Different");
        }
        let original = workspace.document.page().unwrap().clone();
        workspace.finished_scan(false, Ok(report), &ctx);
        assert!(!workspace.status.success);
        assert_eq!(workspace.document.pages().len(), 4);
        assert!(workspace.document.pages()[1].same_view(&original));
        assert_eq!(workspace.document.pages()[3].dimensions(), [80, 36]);
        assert!(workspace.edits.placement.is_none());
    }
}

#[test]
fn an_empty_transfer_and_an_interrupted_cleanup_cannot_consume_the_target() {
    let ctx = egui::Context::default();
    let mut workspace = document(&ctx);
    let history = workspace.edits.history.len();
    let original = workspace.document.page().unwrap().clone();
    assert!(workspace.prepare_placement(Placement::Replace));
    let mut empty = scan_result(20, 16);
    empty.batch.pages.clear();
    workspace.finished_scan(false, Ok(empty), &ctx);
    assert_eq!(workspace.edits.history.len(), history);
    assert!(workspace.document.page().unwrap().same_view(&original));
    assert!(workspace.status.text.contains("unchanged"));
    assert!(workspace.edits.placement.is_none());
    workspace.scanner.options.cleanup.mirror = true;
    assert!(workspace.prepare_placement(Placement::Replace));
    workspace.finished_scan(false, Ok(scan_result(80, 36)), &ctx);
    assert!(workspace.worker.take().is_some());
    workspace.finish(crate::desktop::worker::Outcome::Interrupted, &ctx);
    assert_eq!(workspace.document.pages().len(), 4);
    assert!(workspace.document.pages()[1].same_view(&original));
    assert_eq!(workspace.document.pages()[3].dimensions(), [80, 36]);
    assert!(workspace.edits.placement.is_none());
    assert_eq!(workspace.edits.history.len(), history + 1);
}
