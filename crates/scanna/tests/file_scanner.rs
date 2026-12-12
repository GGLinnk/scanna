use image::DynamicImage;
use scanna::{
    ExportFormat, ImportBatch, Page, ScanArea, ScanPreview, Scanner, ScannerError, scanner,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

fn input(path: &std::path::Path) -> Scanner {
    let pages = [120, 110, 30].map(|width| {
        let image = image::GrayImage::from_fn(width, 70, |x, _| image::Luma([x as u8]));
        let mut page =
            Page::from_image(DynamicImage::ImageLuma8(image), format!("Page {width}")).unwrap();
        page.set_dpi(Some([254., 254.]));
        page
    });
    ExportFormat::Tiff.write_new(&pages, path).unwrap();
    Scanner::from_file(path).unwrap()
}

fn request(device: &Scanner, preview: bool) -> scanna::ScanRequest {
    let source = &scanner::sources(device).unwrap()[0];
    source.request(device, source.defaults(), preview).unwrap()
}

#[test]
fn a_late_area_error_keeps_only_the_two_completed_rectangles() {
    let temp = tempfile::tempdir().unwrap();
    let device = input(&temp.path().join("Book.tiff"));
    let mut scan = request(&device, false);
    scan.area = Some(ScanArea {
        left: 1.,
        top: 0.,
        width: 9.,
        height: 6.,
    });
    let (tx, rx) = mpsc::channel();
    let observer = ScanPreview::new(|_| {}).on_page(move |page| tx.send(page.clone()).unwrap());
    let report = scanner::acquire(scan.clone(), Arc::default(), observer);
    let received: Vec<_> = rx.try_iter().collect();
    assert_eq!(received.len(), 2);
    let result = report.expect("Pages reported to the observer must survive a later failure");
    assert!(matches!(result.issue, Some(ScannerError::Area)));
    assert_eq!(result.batch.pages.len(), 2);
    assert!(result.batch.failures.is_empty() && !result.canceled);
    for (page, seen) in result.batch.pages.iter().zip(received) {
        assert!(page.same_view(&seen));
        assert_eq!(page.uncropped_dimensions(), [90, 60]);
        assert_eq!(page.dpi(), Some([254., 254.]));
        let image = page.render().unwrap().into_luma8();
        assert_eq!(image.get_pixel(0, 0)[0], 10);
        assert_eq!(image.get_pixel(89, 59)[0], 99);
    }
    scan.area.as_mut().unwrap().width = 13.;
    assert!(matches!(
        scanner::acquire(scan, Arc::default(), ScanPreview::new(|_| {})),
        Err(ScannerError::Area)
    ));
}

#[test]
fn preview_and_cancellation_stop_before_a_damaged_next_directory() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Mixed.tiff");
    let device = input(&path);
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(file.metadata().unwrap().len() - 8).unwrap();
    drop(file);
    let all = ImportBatch::from_paths(vec![path]);
    assert_eq!(all.pages.len(), 2);
    assert_eq!(all.failures.len(), 1);
    for preview in [true, false] {
        let stop = Arc::<AtomicBool>::default();
        let cancel = Arc::clone(&stop);
        let observer = ScanPreview::new(|_| {}).on_page(move |_| {
            if !preview {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        let result = scanner::acquire(request(&device, preview), stop, observer).unwrap();
        assert_eq!(result.batch.pages.len(), 1);
        assert_eq!(result.canceled, !preview);
        assert!(result.issue.is_none());
        assert!(
            result.batch.failures.is_empty(),
            "The scan continued past the requested first page"
        );
    }
}

#[cfg(panic = "unwind")]
#[test]
fn an_unwinding_observer_cannot_discard_confirmed_pages_or_replay_them() {
    let dir = tempfile::tempdir().unwrap();
    let device = input(&dir.path().join("Book.tiff"));
    let (tx, rx) = mpsc::channel();
    let observer = ScanPreview::new(|_| {}).on_page(move |page| {
        tx.send(page.clone()).unwrap();
        if page.dimensions()[0] == 110 {
            panic!("Simulated loss of the transfer thread on the second page");
        }
    });
    let mut task = scanna::ScanTask::start(request(&device, false), observer).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let result = loop {
        if let Some(result) = task.poll() {
            break result.unwrap();
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert!(matches!(result.issue, Some(ScannerError::Interrupted)));
    let received: Vec<_> = rx.try_iter().collect();
    assert_eq!(received.len(), 2);
    assert_eq!(result.batch.pages.len(), 2);
    for (page, original) in result.batch.pages.iter().zip(received) {
        assert!(page.same_view(&original));
    }
    assert!(task.finished() && task.poll().is_none());
}

#[test]
fn the_unbounded_axis_tracks_each_tiff_page_after_its_own_offset() {
    let temp = tempfile::tempdir().unwrap();
    let device = input(&temp.path().join("Sizes.tiff"));
    let mut scan = request(&device, false);
    scan.area = Some(ScanArea {
        left: 1.,
        top: 2.,
        height: 3.,
        ..ScanArea::FULL
    });
    assert_eq!(scan.area_pixels().unwrap(), None);
    let result = scanner::acquire(scan, Arc::default(), ScanPreview::new(|_| {})).unwrap();
    assert!(result.issue.is_none());
    assert_eq!(result.batch.pages.len(), 3);
    for (page, width) in result.batch.pages.iter().zip([110, 100, 20]) {
        assert_eq!(page.dimensions(), [width, 30]);
        let pixels = page.render().unwrap().into_luma8();
        assert_eq!(pixels.get_pixel(0, 0)[0], 10);
        assert_eq!(pixels.get_pixel(width - 1, 29)[0], (width + 9) as u8);
    }
}
