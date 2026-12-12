use super::{Workspace, flatbed, scan_result};
use crate::document::PaperFormat;
use eframe::egui;

#[test]
fn rotating_a_page_preserves_the_active_areas_in_place_and_in_history() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.add_batch(scan_result(81, 65).batch, &ctx);
    let regions = vec![[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
    w.edits.page_regions = regions.clone();
    w.edits.page_region = 1;
    let original = w.document.page().unwrap().regions(&regions).unwrap();
    w.rotate(false, &ctx);
    assert_eq!(w.edits.page_regions.len(), 2);
    assert_eq!(w.edits.page_region, 1);
    let rotated = w.edits.page_regions.clone();
    let views = w.document.page().unwrap().regions(&rotated).unwrap();
    assert_eq!(views[0].dimensions(), [65, 41]);
    assert_eq!(views[1].dimensions(), [65, 40]);
    for (view, before) in views.iter().zip(original) {
        assert_eq!(view.render().unwrap(), before.render().unwrap().rotate270());
    }
    w.undo(&ctx);
    assert_eq!(w.document.page().unwrap().dimensions(), [81, 65]);
    assert_eq!(w.edits.page_regions, regions);
    assert_eq!(w.edits.page_region, 1);
    w.redo(&ctx);
    assert_eq!(w.edits.page_regions, rotated);
    assert_eq!(w.edits.page_region, 1);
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
    assert_eq!(w.edits.page_regions, regions);
    assert_eq!(w.edits.page_region, 1);
    w.redo(&ctx);
    assert_eq!(w.edits.page_regions[1], [0.7, 0., 1., 1.]);
    assert_eq!(w.edits.page_region, 1);
    assert!(!w.dirty);
    w.set_areas(false, w.edits.page_regions.clone(), 0);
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
    assert_eq!(w.scanner.series_pages(), Some(2));
    assert!(w.can_split_areas());
    w.show_scanner_preview(true);
    assert!(!w.can_frame_areas());
    assert!(!w.can_split_areas());
    w.split_areas(&ctx);
    assert_eq!(w.document.pages().len(), 2);
    w.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(w.scanner.series_pages(), Some(4));
    assert_eq!(w.scanner.options.regions, scanna::Page::BOOK_SPREAD);
}
