use super::{Outcome, Worker, mpsc};
use scanna::{Acquisition, Page, ScannerError};

fn worker() -> (Worker, mpsc::Sender<Outcome>, mpsc::Sender<Page>) {
    let (sender, result) = mpsc::channel();
    let (pages, incoming) = mpsc::channel();
    let worker = Worker {
        label: "Scanning",
        result: Some(result),
        scan_preview: Default::default(),
        completed: Vec::new(),
        recent: Default::default(),
        incoming,
    };
    (worker, sender, pages)
}

fn page(index: usize) -> Page {
    Page::from_image(image::DynamicImage::new_luma8(8, 8), index.to_string()).unwrap()
}

#[test]
fn a_lost_worker_keeps_evicted_thumbnails_and_the_last_incoming_page_in_order() {
    let (mut worker, result, incoming) = worker();
    let ctx = eframe::egui::Context::default();
    for index in 1..=5 {
        incoming.send(page(index)).unwrap();
    }
    worker.receive_pages(&ctx);
    assert_eq!(worker.recent.len(), 4);
    assert_eq!(worker.received(), 5);
    assert!(worker.poll().is_none());
    incoming.send(page(6)).unwrap();
    drop(result);
    let Some(Outcome::Scanned {
        preview: false,
        copies: None,
        result: Ok(report),
    }) = worker.poll()
    else {
        panic!("Expected an interrupted scan with completed pages");
    };
    assert!(matches!(report.issue, Some(ScannerError::Interrupted)));
    let names: Vec<_> = report.batch.pages.iter().map(Page::name).collect();
    assert_eq!(names, ["1", "2", "3", "4", "5", "6"]);
    assert!(worker.poll().is_none());
}

#[test]
fn normal_completion_releases_the_backup_without_duplicating_pages() {
    let (mut worker, result, incoming) = worker();
    let mut report = Acquisition::default();
    let scan = page(1);
    incoming.send(scan.clone()).unwrap();
    worker.receive_pages(&eframe::egui::Context::default());
    report.batch.pages.push(scan);
    result
        .send(Outcome::Scanned {
            preview: false,
            copies: None,
            result: Ok(report),
        })
        .unwrap();
    drop(result);
    let Some(Outcome::Scanned {
        result: Ok(report), ..
    }) = worker.poll()
    else {
        panic!("Expected a completed scan");
    };
    assert!(report.issue.is_none());
    assert_eq!(report.batch.pages.len(), 1);
    assert_eq!(worker.received(), 0);
    assert!(worker.poll().is_none());
}

#[test]
fn disconnection_without_a_completed_page_cannot_invent_a_scan() {
    let (mut worker, result, _incoming) = worker();
    drop(result);
    assert!(matches!(worker.poll(), Some(Outcome::Interrupted)));
    assert!(worker.poll().is_none());
}
