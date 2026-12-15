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
    feeder("duplex")
}

fn feeder(id: &str) -> ScanRequest {
    let device = Scanner::sample();
    let feeder = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.id == id)
        .unwrap();
    feeder.request(&device, feeder.defaults(), false).unwrap()
}

#[test]
fn inspecting_a_side_does_not_redirect_or_filter_the_next_delivery() {
    use scanna::{PageNumber, ScanReview};
    let mut request = feeder("duplex-mixed");
    request.page_limit = Some(6);
    let mut review = ScanReview::default();
    let first = PageNumber::from_index(0).unwrap();
    assert_eq!(review.position(), None);
    assert!(!review.select(Some(first)));
    let report = scanner::acquire_with_pages(
        request,
        Arc::default(),
        ScanPreview::new(|_| {}),
        |number, page| {
            review.extend([page]);
            assert_eq!(review.sides().len(), number);
            if number == 1 {
                assert!(review.select(Some(first)));
            }
            assert!(!review.select(PageNumber::from_index(number)));
            assert_eq!(review.selection(), Some(first));
            assert_eq!(review.position(), Some(first));
        },
    )
    .unwrap();
    assert_eq!(report.delivered, 6);
    assert!(review.select(PageNumber::from_index(1)));
    assert_eq!(
        review.sides()[review.position().unwrap().index()].sheet_side(),
        Some(SheetSide::Back)
    );
    assert!(review.select(None));
    assert_eq!(review.selection(), None);
    assert_eq!(review.position(), PageNumber::from_index(5));
    let faces: Vec<_> = review
        .into_sides()
        .iter()
        .map(|page| page.sheet_side().unwrap())
        .collect();
    assert_eq!(faces, [SheetSide::Front, SheetSide::Back].repeat(3));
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
    let root = tempfile::tempdir().unwrap();
    let copies = scanna::PageCopies::new(root.path(), ExportFormat::Tiff)
        .unwrap()
        .with_tiff_groups(true)
        .unwrap();
    let (preview, task) = copies.attach(&profile, ScanPreview::new(|_| {})).unwrap();
    let report = profile
        .acquire_with_pages(
            DuplexBack::Rotate180,
            stop.clone(),
            preview,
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
    let read = scanna::ImportBatch::from_paths(task.finish().unwrap());
    assert!(read.failures.is_empty());
    assert_eq!(read.pages.len(), views.len());
    for (index, view) in views.iter().enumerate() {
        let copy = &read.pages[index];
        assert_eq!(copy.group(), view.group());
        assert_eq!(copy.sheet_side(), view.sheet_side());
        assert_eq!(copy.render().unwrap(), view.render().unwrap());
        assert_eq!(copy.tiff_group(), None);
        assert_eq!(view.tiff_group(), None);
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

#[test]
fn copies_are_committed_in_area_order_while_the_feeder_is_still_running() {
    use scanna::{ImportBatch, PageCopies};
    let root = tempfile::tempdir().unwrap();
    let occupied = root.path().join("Scan 0001");
    std::fs::write(&occupied, b"preserve").unwrap();
    let mut profile = ScanProfile {
        request: Some(duplex()),
        regions: Page::BOOK_SPREAD.to_vec(),
        group: "Private name".into(),
        ..Default::default()
    };
    profile.request.as_mut().unwrap().page_limit = Some(4);
    profile.cleanup.pixel_crop = Some([40, 20, 200, 125]);
    profile.export.after_save = Some(root.path().join("absent-program.exe"));
    let (published, paths_seen) = mpsc::channel();
    let copies = PageCopies::new(root.path(), ExportFormat::Tiff)
        .unwrap()
        .on_saved(move |path| {
            published
                .send((path.to_owned(), image::image_dimensions(path).unwrap()))
                .unwrap()
        });
    let (progress, seen) = mpsc::channel();
    let events = ScanPreview::new(|_| {}).on_page(move |page| {
        progress.send(page.sheet_side()).unwrap();
    });
    let (events, task) = copies.attach(&profile, events).unwrap();
    let held = events.clone();
    let first = root.path().join("Scan 0002/Page 0001.tiff");
    let mut notifications = Vec::new();
    let mut processed = Vec::new();
    let report = profile
        .acquire_with_pages(
            DuplexBack::Rotate180,
            Arc::default(),
            events,
            |number, page| {
                assert_eq!(seen.try_recv().unwrap(), page.sheet_side());
                if number == 3 {
                    // With one waiting side, acceptance of side three requires side one on disk.
                    assert_eq!(image::image_dimensions(&first).unwrap(), (200, 125));
                    notifications.extend(paths_seen.try_iter());
                    assert!(notifications.len() >= 2);
                    assert_eq!(notifications[0], (first.clone(), (200, 125)));
                }
                profile.process_into(vec![page], &mut processed).unwrap();
            },
        )
        .unwrap();
    assert_eq!(report.delivered, 4);
    let paths = task.finish().unwrap();
    drop(held);
    assert_eq!(paths.len(), 8);
    assert_eq!(paths[0], first);
    assert_eq!(paths[7], root.path().join("Scan 0002/Page 0008.tiff"));
    notifications.extend(paths_seen.try_iter());
    assert!(notifications.iter().map(|(path, _)| path).eq(&paths));
    let read = ImportBatch::from_paths(paths);
    assert!(read.failures.is_empty());
    assert_eq!(read.pages.len(), processed.len());
    for (copy, view) in read.pages.iter().zip(processed) {
        assert_eq!(copy.group(), None);
        assert_eq!(copy.sheet_side(), view.sheet_side());
        assert_eq!(copy.dpi(), view.dpi());
        assert_eq!(copy.render().unwrap(), view.render().unwrap());
    }
    assert_eq!(std::fs::read(occupied).unwrap(), b"preserve");
}

#[test]
fn an_observer_failure_keeps_the_file_it_received_and_reports_no_failed_destination() {
    let dir = tempfile::tempdir().unwrap();
    let mut request = duplex();
    request.page_limit = Some(2);
    let profile = ScanProfile {
        request: Some(request),
        ..Default::default()
    };
    let copies = scanna::PageCopies::new(dir.path(), ExportFormat::Tiff)
        .unwrap()
        .on_saved(|_| panic!("Observer stopped"));
    let (events, task) = copies.attach(&profile, ScanPreview::new(|_| {})).unwrap();
    let capture = profile.acquire(Arc::default(), events).unwrap();
    assert_eq!(capture.batch.pages.len(), 2);
    let failure = task.finish().unwrap_err();
    assert!(matches!(
        failure.reason,
        scanna::DocumentError::PageCopyObserver
    ));
    assert_eq!(failure.destination, None);
    assert_eq!(
        &*failure.committed,
        [dir.path().join("Scan 0001/Page 0001.tiff")]
    );
    assert!(image::open(&failure.committed[0]).is_ok());
}

#[test]
fn copy_errors_leave_the_first_valid_area_on_disk_and_previews_never_write() {
    let root = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile {
        request: Some(duplex()),
        regions: vec![[0., 0., 0.9, 1.], [0.9, 0., 1., 1.]],
        ..Default::default()
    };
    profile.request.as_mut().unwrap().page_limit = Some(2);
    profile.cleanup.pixel_crop = Some([0, 0, 500, 500]);
    assert!(scanna::PageCopies::new(root.path(), ExportFormat::Pdf).is_err());
    let copies = scanna::PageCopies::new(root.path(), ExportFormat::Png).unwrap();
    assert!(matches!(
        copies.clone().with_tiff_groups(true),
        Err(scanna::DocumentError::PageGroupFormat)
    ));
    let (paths, received) = mpsc::channel();
    let copies = copies.on_saved(move |path| paths.send(path.to_owned()).unwrap());
    let (preview, writer) = copies.attach(&profile, ScanPreview::new(|_| {})).unwrap();
    let capture = profile.acquire(Arc::default(), preview).unwrap();
    assert_eq!(capture.batch.pages.len(), 2);
    let failure = writer.finish().unwrap_err();
    assert_eq!(failure.committed.len(), 1);
    assert!(received.try_iter().eq(failure.committed.iter().cloned()));
    assert_eq!(
        image::image_dimensions(&failure.committed[0]).unwrap(),
        (500, 500)
    );
    profile.request.as_mut().unwrap().preview = true;
    assert!(copies.attach(&profile, ScanPreview::new(|_| {})).is_err());
    assert_eq!(root.path().read_dir().unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn a_link_cannot_redirect_the_next_scan_into_another_folder() {
    let folder = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let mut request = duplex();
    request.page_limit = Some(2);
    let profile = ScanProfile {
        request: Some(request),
        ..Default::default()
    };
    let copies = scanna::PageCopies::new(folder.path(), ExportFormat::Png).unwrap();
    let scan = || {
        let (preview, task) = copies.attach(&profile, ScanPreview::new(|_| {})).unwrap();
        let report = profile.acquire(Arc::default(), preview).unwrap();
        assert_eq!(report.batch.pages.len(), 2);
        task.finish()
    };
    let saved = scan().unwrap();
    let original = saved[0].parent().unwrap();
    let previous = folder.path().join("original");
    std::fs::rename(original, &previous).unwrap();
    std::os::unix::fs::symlink(other.path(), original).unwrap();
    assert!(scan().unwrap_err().committed.is_empty());
    assert_eq!(other.path().read_dir().unwrap().count(), 0);
    assert_eq!(previous.read_dir().unwrap().count(), 2);
}
