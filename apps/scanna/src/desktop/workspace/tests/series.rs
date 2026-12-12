use super::{Workspace, flatbed, scan_result};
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
