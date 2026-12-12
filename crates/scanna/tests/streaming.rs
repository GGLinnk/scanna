//! Verify that completed captures leave the transfer independently of the final report.

use scanna::{
    DuplexBack, ExportFormat, Page, ScanArea, ScanPreview, ScanProfile, ScanRequest, Scanner,
    ScannerError, SheetSide, scanner,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

fn duplex() -> ScanRequest {
    let device = Scanner::sample();
    let feeder = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.id == "duplex")
        .unwrap();
    feeder.request(&device, feeder.defaults(), false).unwrap()
}

#[test]
fn the_consumer_controls_the_lifetime_of_each_snapshot_and_the_next_handoff() {
    let mut request = duplex();
    request.page_limit = Some(2);
    let (progress, events) = mpsc::channel();
    let preview = ScanPreview::new(|_| {}).on_page(move |page| {
        progress.send(page.snapshot_path().to_owned()).unwrap();
    });
    let caller = std::thread::current().id();
    let mut sides = Vec::new();
    let report = scanner::acquire_with_pages(request, Arc::default(), preview, |number, page| {
        assert_eq!(std::thread::current().id(), caller);
        assert_eq!(number, sides.len() + 1);
        let path = events.try_recv().unwrap();
        assert_eq!(page.snapshot_path(), path);
        assert!(path.is_file());
        sides.push(page.sheet_side().unwrap());
        drop(page);
        assert!(!path.exists(), "The transfer still owns the snapshot");
        assert!(events.try_recv().is_err());
    })
    .unwrap();
    assert!(report.issue.is_none() && report.failures.is_empty() && !report.canceled);
    assert_eq!(report.delivered, 2);
    assert_eq!(sides, [SheetSide::Front, SheetSide::Back]);
}

#[test]
fn canceling_from_a_consumer_keeps_the_corrected_pair_and_prevents_another_sheet() {
    let profile = ScanProfile {
        request: Some(duplex()),
        regions: Page::BOOK_SPREAD.to_vec(),
        group: "Archive".into(),
        ..Default::default()
    };
    let stop = Arc::<AtomicBool>::default();
    let mut views = Vec::new();
    let append = profile.prepare_processing().unwrap();
    let report = profile
        .acquire_with_pages(
            DuplexBack::Rotate180,
            stop.clone(),
            ScanPreview::new(|_| {}),
            |number, page| {
                append(page, &mut views).unwrap();
                if number == 2 {
                    stop.store(true, Ordering::Relaxed);
                }
            },
        )
        .unwrap();
    assert!(report.canceled && report.issue.is_none() && report.failures.is_empty());
    assert_eq!(report.delivered, 2);
    assert_eq!(views.len(), 4);
    for (index, view) in views.iter().enumerate() {
        let side = if index < 2 {
            SheetSide::Front
        } else {
            SheetSide::Back
        };
        assert_eq!(view.sheet_side(), Some(side));
        assert_eq!(view.group(), Some("Archive"));
        assert_eq!(view.dimensions(), [660, 820]);
        assert!(view.snapshot_path().is_file());
    }
    let raw = image::open(views[2].snapshot_path()).unwrap();
    assert_eq!(
        views[2].render().unwrap(),
        raw.rotate180().crop_imm(0, 0, 660, 820)
    );
}

#[test]
fn releasing_many_tiff_pages_leaves_no_transfer_owned_snapshots() {
    const PAGES: usize = 64;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("stack.tiff");
    let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Input".into()).unwrap();
    ExportFormat::Tiff
        .write_new(&vec![page; PAGES], &path)
        .unwrap();
    let device = Scanner::from_file(&path).unwrap();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source.request(&device, source.defaults(), false).unwrap();
    let report = scanner::acquire_with_pages(
        request,
        Arc::default(),
        ScanPreview::new(|_| {}),
        |_, page| {
            let path = page.snapshot_path().to_owned();
            drop(page);
            assert!(!path.exists());
        },
    )
    .unwrap();
    assert!(report.issue.is_none() && report.failures.is_empty() && !report.canceled);
    assert_eq!(report.delivered, PAGES);
}

#[test]
fn a_late_area_error_keeps_the_first_owned_page_and_the_source_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("areas.tiff");
    let pages = [300, 75].map(|width| {
        let mut page =
            Page::from_image(image::DynamicImage::new_luma8(width, 120), "Source".into()).unwrap();
        page.set_dpi(Some([100., 100.]));
        page
    });
    ExportFormat::Tiff.write_new(&pages, &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    let device = Scanner::from_file(&path).unwrap();
    let source = &scanner::sources(&device).unwrap()[0];
    let mut request = source.request(&device, source.defaults(), false).unwrap();
    request.area = Some(ScanArea {
        left: 0.,
        top: 0.,
        width: 25.4,
        height: 25.4,
    });
    let mut saved = Vec::new();
    let report = scanner::acquire_with_pages(
        request,
        Arc::default(),
        ScanPreview::new(|_| {}),
        |_, page| saved.push(page),
    )
    .unwrap();
    assert!(matches!(report.issue, Some(ScannerError::Area)));
    assert_eq!(report.delivered, 1);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].dimensions(), [100, 100]);
    assert!(saved[0].render().is_ok());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[cfg(panic = "unwind")]
#[test]
fn an_unwinding_consumer_releases_the_transfer_and_keeps_earlier_pages() {
    let mut kept = Vec::new();
    let report = scanner::acquire_with_pages(
        duplex(),
        Arc::default(),
        ScanPreview::new(|_| {}),
        |number, page| {
            assert_ne!(number, 2, "interrupt the consumer");
            kept.push(page);
        },
    )
    .unwrap();
    assert!(report.canceled);
    assert!(matches!(report.issue, Some(ScannerError::Interrupted)));
    assert_eq!(report.delivered, 2);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].render().is_ok());
}

#[test]
fn rejected_sheet_boundaries_never_reach_the_consumer() {
    let mut request = duplex();
    request.page_limit = Some(1);
    let mut invoked = false;
    let report =
        scanner::acquire_with_pages(request, Arc::default(), ScanPreview::new(|_| {}), |_, _| {
            invoked = true
        });
    assert!(matches!(report, Err(ScannerError::PageLimit)));
    assert!(!invoked);
}
