use scanna::{ScanPreview, Scanner, scanner};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[test]
fn duplex_test_source_preserves_sheet_order_and_honors_cancel() {
    let device = Scanner::sample();
    let sources = scanner::sources(&device).unwrap();
    let source = sources.iter().find(|s| s.id == "duplex").unwrap();
    assert!(source.request(&device, source.defaults(), true).is_none());
    let request = source.request(&device, source.defaults(), false).unwrap();
    let complete =
        scanner::acquire(request.clone(), Arc::default(), ScanPreview::new(|_| {})).unwrap();
    let names: Vec<_> = complete.batch.pages.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "Sheet 1 · Front",
            "Sheet 1 · Back",
            "Sheet 2 · Front",
            "Sheet 2 · Back"
        ]
    );
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    let canceled = scanner::acquire(
        request,
        stop,
        ScanPreview::new(move |_| signal.store(true, Ordering::Relaxed)),
    )
    .unwrap();
    assert!(canceled.canceled);
    assert_eq!(canceled.batch.pages.len(), 1);
}

#[test]
fn flatbed_preview_is_reduced_and_grayscale_is_selectable() {
    let device = Scanner::sample();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source
        .request(&device, [Some(300), Some(2), None, None], true)
        .unwrap();
    assert_eq!(request.resolution, Some(96));
    let preview = scanner::acquire(request, Arc::default(), ScanPreview::new(|_| {})).unwrap();
    let page = &preview.batch.pages[0];
    assert_eq!(page.dimensions(), [844, 524]);
    assert_eq!(page.dpi(), Some([96., 96.]));
    assert_eq!(page.render().unwrap().color(), image::ColorType::L8);
}

#[test]
fn asynchronous_duplex_scan_yields_each_snapshot_once_before_completion() {
    let device = Scanner::sample();
    let source = scanner::sources(&device).unwrap().remove(2);
    let request = source.request(&device, source.defaults(), false).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let preview = ScanPreview::new(|_| {}).on_page(move |page| tx.send(page.clone()).unwrap());
    let mut task = scanna::ScanTask::start(request, preview).unwrap();
    let start = std::time::Instant::now();
    let result = loop {
        if let Some(result) = task.poll() {
            break result.unwrap();
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(30));
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let received: Vec<_> = rx.try_iter().collect();
    assert_eq!(received.len(), 4);
    for (page, original) in received.iter().zip(&result.batch.pages) {
        assert!(page.same_view(original));
    }
    assert!(task.finished());
    assert!(task.poll().is_none());
}

#[test]
fn unset_driver_dpi_uses_the_nearest_document_resolution_without_changing_valid_preferences() {
    let scanner = Scanner::sample();
    let mut source = scanner::sources(&scanner).unwrap().remove(0);
    let valid = source.defaults();
    assert_eq!(valid[0], Some(150));
    let resolution = source.resolution.as_mut().unwrap();
    resolution.current = 0;
    resolution.values = scanna::scanner::Values::Range {
        min: 1,
        max: 1200,
        step: 1,
    };
    assert_eq!(source.defaults()[0], Some(300));
    let resolution = source.resolution.as_mut().unwrap();
    resolution.current = -1;
    resolution.values = scanna::scanner::Values::List(vec![75, 150, 240, 600]);
    assert_eq!(source.defaults()[0], Some(240));
    assert_eq!(
        source
            .request(&scanner, source.defaults(), true)
            .unwrap()
            .resolution,
        Some(75)
    );
}

#[test]
fn file_source_preserves_tiff_pages_and_limits_previews_to_one_sheet() {
    use scanna::{ExportFormat, Page};
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Café #2.tif");
    let pages = [8, 12].map(|width| {
        Page::from_image(image::DynamicImage::new_rgb8(width, 10), "Page".into()).unwrap()
    });
    ExportFormat::Tiff.write_new(&pages, &path).unwrap();
    let file = Scanner::from_file(&path).unwrap();
    let saved = Scanner::from_file_id(&file.id).unwrap();
    assert_eq!(saved.id, file.id);
    assert!(Scanner::from_file_id("file://remote.invalid/source.png").is_err());
    let source = &scanner::sources(&file).unwrap()[0];
    for (preview, expected) in [(true, vec![8]), (false, vec![8, 12])] {
        let request = source.request(&file, source.defaults(), preview).unwrap();
        let result = scanner::acquire(request, Arc::default(), ScanPreview::new(|_| {})).unwrap();
        assert_eq!(
            result
                .batch
                .pages
                .iter()
                .map(|p| p.dimensions()[0])
                .collect::<Vec<_>>(),
            expected
        );
        assert!(result.batch.failures.is_empty());
    }
}

#[test]
fn acquisition_limits_apply_before_processing_and_stop_page_callbacks() {
    let device = Scanner::sample();
    for source in scanner::sources(&device).unwrap() {
        let mut request = source.request(&device, source.defaults(), false).unwrap();
        request.page_limit = Some(0);
        assert!(!request.valid_limit());
        request.page_limit = Some(1);
        if !source.feeder || source.duplex {
            assert!(matches!(
                scanner::acquire(request.clone(), Arc::default(), ScanPreview::new(|_| {})),
                Err(scanna::ScannerError::PageLimit)
            ));
        }
        if !source.feeder {
            continue;
        }
        let mut stale = request.clone();
        stale.feeder_duplex = Some(!source.duplex);
        stale.page_limit = Some(2);
        assert!(matches!(
            scanner::acquire(stale, Arc::default(), ScanPreview::new(|_| {})),
            Err(scanna::ScannerError::SourceMissing)
        ));
        let count = if source.duplex { 2 } else { 1 };
        request.page_limit = Some(count);
        let (tx, rx) = std::sync::mpsc::channel();
        let preview = ScanPreview::new(|_| {}).on_page(move |_| tx.send(()).unwrap());
        let result = scanner::acquire(request, Arc::default(), preview).unwrap();
        assert_eq!(rx.try_iter().count(), count as usize);
        assert_eq!(result.batch.pages.len(), count as usize);
        assert!(!result.canceled && result.issue.is_none());
    }
}

#[test]
fn the_same_physical_sheet_survives_preview_and_scan_at_different_resolutions() {
    use scanna::{PaperFormat, ScanArea};
    let device = Scanner::sample();
    let source = &scanner::sources(&device).unwrap()[0];
    let mut area = ScanArea::from_paper(PaperFormat::A6).unwrap().transposed();
    area.left = 12.7;
    area.top = 6.35;
    for (preview, expected) in [(true, [48, 24, 559, 397]), (false, [150, 75, 1748, 1240])] {
        let mut request = source
            .request(&device, [Some(300), Some(3), None, None], preview)
            .unwrap();
        assert_eq!(request.area_pixels().unwrap(), None);
        request.area = Some(area);
        assert_eq!(request.area_pixels().unwrap(), Some(expected));
        let result =
            scanner::acquire(request.clone(), Arc::default(), ScanPreview::new(|_| {})).unwrap();
        assert_eq!(
            result.batch.pages[0].dimensions(),
            [expected[2], expected[3]]
        );
        request.area = Some(area.transposed());
        assert!(request.area_pixels().is_err());
        assert!(
            scanner::acquire(request.clone(), Arc::default(), ScanPreview::new(|_| {})).is_err()
        );
        request.scanner_id = "unopened".to_owned();
        assert!(request.area_pixels().unwrap().is_some());
        request.resolution = None;
        assert_eq!(request.area_pixels().unwrap(), None);
        request.area.as_mut().unwrap().width = 0.;
        assert!(request.area_pixels().is_err());
    }
}

#[test]
fn restoring_a_source_requires_its_original_device_controls_and_feed() {
    let scanner = Scanner::sample();
    let inputs = scanner::sources(&scanner).unwrap();
    let index = inputs
        .iter()
        .position(|source| source.id == "duplex")
        .unwrap();
    let source = &inputs[index];
    let request = source.request(&scanner, source.defaults(), false).unwrap();
    assert_eq!(request.settings(), source.defaults());
    assert_eq!(scanner.restore_source(&inputs, &request), Some(index));
    let other = Scanner::airscan("https://other.local").unwrap();
    assert!(other.restore_source(&inputs, &request).is_none());
    let mut simplex = inputs.clone();
    simplex[index].duplex = false;
    assert!(scanner.restore_source(&simplex, &request).is_none());
    let mut changed = request.clone();
    changed.resolution = Some(600);
    assert!(scanner.restore_source(&inputs, &changed).is_none());
    let mut changed = request.clone();
    changed.brightness = Some(20);
    assert!(scanner.restore_source(&inputs, &changed).is_none());
    let mut changed = request.clone();
    changed.color = Some(scanner::AIRSCAN_GRAY16);
    assert!(scanner.restore_source(&inputs, &changed).is_none());
    let mut legacy = request;
    legacy.feeder_duplex = None;
    legacy.resolution = None;
    legacy.color = None;
    assert_eq!(scanner.restore_source(&inputs, &legacy), Some(index));
    legacy.preview = true;
    assert!(scanner.restore_source(&inputs, &legacy).is_none());
}
