use super::{Workspace, flatbed, scan_result};
use crate::document::PaperFormat;
use eframe::egui;

#[test]
fn rotating_a_page_preserves_the_active_areas_in_place_and_in_history() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(81, 65).batch, &ctx);
    let regions = vec![[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
    w.set_areas(false, regions.clone(), 1);
    let original = w.document.page().unwrap().regions(&regions).unwrap();
    w.rotate(false, &ctx);
    assert_eq!(w.page_areas().0.len(), 2);
    assert_eq!(w.page_areas().1, 1);
    let rotated = w.page_areas().0.to_vec();
    let views = w.document.page().unwrap().regions(&rotated).unwrap();
    assert_eq!(views[0].dimensions(), [65, 41]);
    assert_eq!(views[1].dimensions(), [65, 40]);
    for (view, before) in views.iter().zip(original) {
        assert_eq!(view.render().unwrap(), before.render().unwrap().rotate270());
    }
    w.undo(&ctx);
    assert_eq!(w.document.page().unwrap().dimensions(), [81, 65]);
    assert_eq!(w.page_areas().0, regions);
    assert_eq!(w.page_areas().1, 1);
    w.redo(&ctx);
    assert_eq!(w.page_areas().0, rotated);
    assert_eq!(w.page_areas().1, 1);
}

#[test]
fn choosing_paper_keeps_the_numbered_bed_areas_and_next_capture_order() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    let regions = vec![[0., 0., 0.25, 1.], [0.25, 0., 1., 1.]];
    w.scanner.use_regions(regions.clone(), 1);
    w.set_paper_format(PaperFormat::A5);
    assert_eq!(w.scanner.options.regions, regions);
    assert_eq!(w.scanner.region, 1);
    assert_eq!(w.scanner.crop, regions[1]);
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    let pages = w.document.pages();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].dimensions(), [20, 60]);
    assert_eq!(pages[1].dimensions(), [60, 60]);
    assert!(pages.iter().all(|p| p.paper_format() == PaperFormat::A5));
}

#[test]
fn dragging_an_area_has_one_undo_step_and_preserves_the_active_number() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(81, 65).batch, &ctx);
    w.dirty = false;
    let regions = scanna::Page::BOOK_SPREAD.to_vec();
    w.set_areas(false, regions.clone(), 1);
    let checkpoint = w.edits.history.len();
    w.set_crop([0.6, 0., 1., 1.]);
    w.set_crop([0.7, 0., 1., 1.]);
    assert_eq!(w.edits.history.len(), checkpoint + 1);
    w.undo(&ctx);
    assert_eq!(w.page_areas().0, regions);
    assert_eq!(w.page_areas().1, 1);
    w.redo(&ctx);
    assert_eq!(w.page_areas().0[1], [0.7, 0., 1., 1.]);
    assert_eq!(w.page_areas().1, 1);
    assert!(
        w.dirty,
        "Dragging an output area changes the exported document"
    );
    w.dirty = false;
    w.set_areas(false, w.page_areas().0.to_vec(), 0);
    assert!(!w.dirty, "Focus alone leaves the saved output unchanged");
    assert_eq!(w.edits.history.len(), checkpoint + 1);
}

#[test]
fn keyboard_framing_keeps_bed_and_document_areas_independent_during_a_series() {
    let ctx = egui::Context::default();
    let mut w = flatbed();
    w.finished_scan(true, Ok(scan_result(80, 60)), &ctx);
    w.frame_book();
    assert_eq!(w.scanner.options.regions, scanna::Page::BOOK_SPREAD);
    assert!(!w.can_split_areas());
    assert!(w.scanner.begin_series());
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    w.frame_book();
    w.split_areas(&ctx);
    assert_eq!(w.document.pages().len(), 3);
    assert_eq!(w.scanner.series_pages(), Some(3));
    w.undo(&ctx);
    assert_eq!(w.document.pages().len(), 2);
    assert_eq!(w.scanner.series_pages(), Some(3));
    assert!(w.can_split_areas());
    w.show_scanner_preview(true);
    assert!(!w.can_frame_areas());
    assert!(!w.can_split_areas());
    w.split_areas(&ctx);
    assert_eq!(w.document.pages().len(), 2);
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(w.document.pages().len(), 4);
    assert_eq!(w.scanner.series_pages(), Some(5));
    assert_eq!(w.scanner.options.regions, scanna::Page::BOOK_SPREAD);
}

#[test]
fn revisiting_a_framed_page_keeps_its_numbered_areas() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(81, 65).batch, &ctx);
    w.frame_book();
    w.add_batch(scan_result(32, 24).batch, &ctx);
    w.select(1, &ctx);
    assert!(!w.can_split_areas());
    w.select(0, &ctx);
    assert!(w.can_split_areas());
}

#[test]
fn saving_before_split_uses_only_the_numbered_pixels_in_order() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(80, 60).batch, &ctx);
    w.set_areas(false, vec![[0.75, 0., 1., 1.], [0., 0., 0.5, 1.]], 1);
    let output = w.output_pages();
    assert_eq!(
        output
            .iter()
            .map(scanna::Page::dimensions)
            .collect::<Vec<_>>(),
        [[20, 60], [40, 60]]
    );
    assert_eq!(w.document.pages().len(), 1);
}

#[test]
fn marks_follow_reordered_copies_through_turns_removal_and_undo() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    let mut batch = scan_result(81, 65).batch;
    batch.pages.resize(3, batch.pages[0].clone());
    w.add_batch(batch, &ctx);
    w.frame_book();
    w.select(2, &ctx);
    w.set_areas(false, vec![[0.75, 0., 1., 1.]], 0);
    w.move_pages(Some(0), scanna::PageMove::Later, &ctx);
    assert_eq!(w.document.selection(), Some(1));
    assert_eq!(w.page_areas().0, scanna::Page::BOOK_SPREAD);
    w.select_indices([1, 2].into(), &ctx);
    let target = scanna::GroupTarget::capture(&w.document, &w.group_selection().unwrap()).unwrap();
    assert!(w.group_pages(&target, "Book"));
    w.rotate(true, &ctx);
    let outputs = w.output_pages();
    assert!(outputs.iter().all(|page| page.group() == Some("Book")));
    assert_eq!(
        outputs
            .iter()
            .map(scanna::Page::dimensions)
            .collect::<Vec<_>>(),
        [[65, 41], [65, 40], [65, 20]]
    );
    w.remove(&ctx);
    assert_eq!(w.output_pages()[0].dimensions(), [81, 65]);
    w.undo(&ctx);
    assert_eq!(w.edits.marked, [1, 2].into());
    assert_eq!(w.output_pages().len(), 3);
    w.select(2, &ctx);
    assert_eq!(w.page_areas().0.len(), 1);
    w.set_areas(false, Vec::new(), 0);
    assert_eq!(w.output_pages().len(), 4);
    assert_eq!(w.output_pages()[3].dimensions(), [65, 81]);
    w.undo(&ctx);
    assert_eq!(w.output_pages()[3].dimensions(), [65, 20]);
}

#[test]
fn applying_cleanup_uses_only_the_numbered_views_and_undo_restores_the_frames() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(80, 60).batch, &ctx);
    w.frame_book();
    w.add_batch(scan_result(20, 10).batch, &ctx);
    w.scanner.options.cleanup.mirror = true;
    w.adjust(&ctx, true);
    w.finish_pending_for_test(&ctx);
    assert!(w.status.success, "{}", w.status.text);
    assert_eq!(w.document.selection(), Some(2));
    assert_eq!(w.document.pages().len(), 3);
    for (view, x) in w.document.pages().iter().zip([39, 79, 19]) {
        assert!(view.areas().0.is_empty());
        assert_eq!(view.render().unwrap().to_rgb8().get_pixel(0, 0)[0], x);
    }
    w.undo(&ctx);
    w.select(0, &ctx);
    assert_eq!(w.document.pages().len(), 2);
    assert_eq!(w.page_areas().0, scanna::Page::BOOK_SPREAD);
    // The first crop succeeds and the second is too narrow for this adjustment.
    let areas = vec![[0., 0., 0.75, 1.], [0.75, 0., 1., 1.]];
    w.set_areas(false, areas.clone(), 1);
    let history = w.edits.history.len();
    w.scanner.options.cleanup.pixel_crop = Some([0, 0, 41, 30]);
    w.adjust(&ctx, false);
    w.finish_pending_for_test(&ctx);
    assert!(!w.status.success);
    assert_eq!(w.document.pages().len(), 2);
    assert_eq!(w.edits.history.len(), history);
    assert_eq!(w.page_areas(), (areas.as_slice(), 1));
}

#[test]
fn a_save_clears_the_close_guard_only_for_the_exact_set_of_views() {
    use crate::desktop::worker::Outcome;
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(81, 65).batch, &ctx);
    let complete = |pages| Outcome::Exported(Ok(("spread.pdf".into(), Some(pages))));
    let original = w.output_pages();
    w.frame_book();
    w.finish(complete(original), &ctx);
    assert!(w.dirty);
    let old = w.output_pages();
    w.set_crop([0.1, 0., 0.5, 1.]);
    w.finish(complete(old), &ctx);
    assert!(w.dirty);
    let current = w.output_pages();
    w.activate_area(1);
    w.finish(complete(current), &ctx);
    assert!(!w.dirty);
    w.undo(&ctx);
    assert!(w.dirty);
}

#[test]
fn automatic_series_output_counts_views_without_advancing_the_capture_limit() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut w = flatbed();
    w.add_batch(scan_result(12, 8).batch, &ctx);
    w.frame_book();
    w.scanner.options.output = scanna::OutputPlan {
        directory: dir.path().to_owned(),
        template: "Book {counter:02}".into(),
        automatic: true,
    };
    w.scanner.options.format = scanna::ExportFormat::Png;
    assert!(w.scanner.begin_series());
    w.finished_scan(false, Ok(scan_result(81, 65)), &ctx);
    w.frame_book();
    w.finished_scan(false, Ok(scan_result(28, 12)), &ctx);
    assert_eq!(w.series().unwrap().captures(), 2);
    assert_eq!(w.series_pages(), Some(3));
    w.end_series(&ctx);
    w.finish_pending_for_test(&ctx);
    assert!(w.status.success, "{}", w.status.text);
    let mut files: Vec<_> = dir
        .path()
        .read_dir()
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    files.sort();
    assert_eq!(files.len(), 3);
    for (file, expected) in files.iter().zip(w.document.output_views().skip(2)) {
        assert_eq!(
            image::open(file).unwrap().to_rgb8(),
            expected.render().unwrap().to_rgb8()
        );
    }
    assert!(w.dirty);
}
