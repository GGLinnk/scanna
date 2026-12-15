//! Verify side counts, byte accounting and ownership across one acquisition.

use scanna::{
    ScanHandle, ScanLimitExceeded, ScanLimits, ScanPreview, ScanRequest, Scanner, SheetSide,
    scanner,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use tiff::encoder::{TiffEncoder, colortype};

fn stack(heights: &[u32]) -> (tempfile::TempDir, ScanRequest) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("input.tiff");
    {
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = TiffEncoder::new(file).unwrap();
        for (index, &height) in heights.iter().enumerate() {
            writer
                .new_image::<colortype::Gray16>(1024, height)
                .unwrap()
                .write_data(&vec![index as u16 + 1; 1024 * height as usize])
                .unwrap();
        }
    }
    let device = Scanner::from_file(&path).unwrap();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source.request(&device, source.defaults(), false).unwrap();
    (directory, request)
}

fn limits(sides: u32) -> ScanLimits {
    ScanLimits {
        sides: sides.try_into().unwrap(),
        mebibytes: 1.try_into().unwrap(),
    }
}

#[test]
fn the_transfer_counts_source_samples_once_and_reuses_no_earlier_allowance() {
    let (_directory, request) = stack(&[256, 256, 1]);
    let ceiling = limits(4);
    let events = ScanPreview::new(|_| {}).with_limits(ceiling);
    for _ in 0..2 {
        let report = scanner::acquire(request.clone(), Arc::default(), events.clone()).unwrap();
        assert_eq!(
            report.issue.unwrap().scan_limit(),
            Some(ScanLimitExceeded::Decoded(ceiling.mebibytes))
        );
        assert!(!report.canceled && report.batch.failures.is_empty());
        assert_eq!(report.batch.pages.len(), 2);
        for mut page in report.batch.pages {
            assert_eq!(page.decoded_bytes(), 524_288);
            page.rotate(true);
            assert!(page.set_crop([0., 0., 0.5, 0.5]));
            assert_eq!(page.decoded_bytes(), 524_288);
        }
    }
}

#[test]
fn streaming_releases_only_bytes_and_can_account_for_pages_held_by_the_consumer() {
    let (_directory, request) = stack(&[512, 512, 512]);
    for (count_streamed, sides, expected) in [(false, 3, 3), (false, 2, 2), (true, 3, 1)] {
        let ceiling = limits(sides);
        let mut events = ScanPreview::new(|_| {}).with_limits(ceiling);
        if count_streamed {
            events = events.count_streamed_pages();
        }
        let report =
            scanner::acquire_with_pages(request.clone(), Arc::default(), events, |number, page| {
                assert_eq!(page.decoded_bytes(), ceiling.bytes());
                assert_eq!(
                    page.render().unwrap().as_luma16().unwrap()[(0, 0)].0,
                    [number as u16]
                );
            })
            .unwrap();
        assert_eq!(report.delivered, expected);
        assert!(report.failures.is_empty() && !report.canceled);
        match expected {
            1 => assert_eq!(
                report.issue.unwrap().scan_limit(),
                Some(ScanLimitExceeded::Decoded(ceiling.mebibytes))
            ),
            2 => assert_eq!(
                report.issue.unwrap().scan_limit(),
                Some(ScanLimitExceeded::Sides(ceiling.sides))
            ),
            _ => assert!(report.issue.is_none()),
        }
    }
}

#[test]
fn even_an_owned_stream_rejects_an_oversized_first_side_before_notifying_the_caller() {
    let (_directory, request) = stack(&[513]);
    let ceiling = limits(3);
    let events = ScanPreview::new(|_| {})
        .on_page(|_| panic!("Unexpected observer call"))
        .with_limits(ceiling);
    let error = scanner::acquire_with_pages(request, Arc::default(), events, |_, _| {
        panic!("Unexpected handoff");
    })
    .unwrap_err();
    assert_eq!(
        error.scan_limit(),
        Some(ScanLimitExceeded::Decoded(ceiling.mebibytes))
    );
}

#[test]
fn background_snapshots_are_retained_even_though_the_handle_uses_a_channel() {
    let (_directory, request) = stack(&[320, 320]);
    let ceiling = limits(4);
    let (send, receive) = mpsc::channel();
    let (observer, sides) = mpsc::channel();
    let events = ScanPreview::new(|_| {})
        .with_limits(ceiling)
        .on_page(move |page| observer.send(page.decoded_bytes()).unwrap());
    let transfer =
        ScanHandle::start(request, events, move |report| send.send(report).unwrap()).unwrap();
    transfer.wait().unwrap();
    assert_eq!(transfer.received(), 1);
    assert!(!transfer.cancellation_requested());
    let report = receive.recv().unwrap().unwrap();
    assert_eq!(sides.try_iter().collect::<Vec<_>>(), [655_360]);
    assert_eq!(report.batch.pages.len(), 1);
    assert_eq!(
        report.issue.unwrap().scan_limit(),
        Some(ScanLimitExceeded::Decoded(ceiling.mebibytes))
    );
}

#[test]
fn changing_session_limits_in_a_callback_only_changes_the_next_job() {
    assert_eq!(ScanLimits::current(), ScanLimits::DEFAULT);
    let device = Scanner::sample();
    let source = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.id == "duplex")
        .unwrap();
    let mut request = source.request(&device, source.defaults(), false).unwrap();
    let ceiling = ScanLimits {
        sides: 1.try_into().unwrap(),
        ..ScanLimits::DEFAULT
    };
    ceiling.apply();
    let stop = Arc::new(AtomicBool::new(false));
    let events = ScanPreview::new(|_| {}).on_page(|_| ScanLimits::DEFAULT.apply());
    let report = scanner::acquire(request.clone(), stop.clone(), events).unwrap();
    assert!(!report.canceled && !stop.load(Ordering::Acquire));
    assert_eq!(
        report.issue.unwrap().scan_limit(),
        Some(ScanLimitExceeded::Sides(ceiling.sides))
    );
    assert_eq!(report.batch.pages.len(), 1);
    assert_eq!(report.batch.pages[0].sheet_side(), Some(SheetSide::Front));
    request.page_limit = Some(2);
    let recovered = scanner::acquire(request, stop, ScanPreview::new(|_| {})).unwrap();
    assert!(recovered.issue.is_none());
    assert_eq!(recovered.batch.pages.len(), 2);
    assert_eq!(recovered.batch.pages[1].sheet_side(), Some(SheetSide::Back));
}

#[test]
fn incomplete_rasters_are_rejected_by_their_decoded_layout_before_pixel_input() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sheet.pnm");
    let device = Scanner::from_file(&path).unwrap();
    let limit = limits(2);
    for header in [
        "P4\n1024 1025\n",
        "P5\n1024 1025\n255\n",
        "P5\n1024 513\n65535\n",
        "P6\n1024 342\n255\n",
        "P6\n1024 171\n65535\n",
    ] {
        std::fs::write(&path, header).unwrap();
        let source = &scanner::sources(&device).unwrap()[0];
        let request = source.request(&device, source.defaults(), false).unwrap();
        let events = ScanPreview::new(|_| panic!("No decoded preview"))
            .with_limits(limit)
            .on_page(|_| panic!("No completed side"));
        let error = scanner::acquire(request.clone(), Arc::default(), events.clone())
            .err()
            .unwrap();
        assert_eq!(
            error.scan_limit(),
            Some(ScanLimitExceeded::Decoded(limit.mebibytes)),
            "{header}"
        );
        // The same incomplete source fits a larger allowance and reaches the pixel reader.
        let report = scanner::acquire(
            request,
            Arc::default(),
            events.with_limits(ScanLimits::DEFAULT),
        )
        .unwrap();
        assert!(report.issue.is_none() && report.batch.pages.is_empty());
        assert_eq!(report.batch.failures.len(), 1);
    }
}

#[test]
fn a_rejected_sample_never_publishes_a_full_preview() {
    let device = Scanner::sample();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source.request(&device, source.defaults(), false).unwrap();
    let ceiling = limits(1);
    let events = ScanPreview::new(|_| panic!("No rejected sample")).with_limits(ceiling);
    let error = scanner::acquire(request, Arc::default(), events)
        .err()
        .unwrap();
    assert_eq!(
        error.scan_limit(),
        Some(ScanLimitExceeded::Decoded(ceiling.mebibytes))
    );
}

#[test]
fn each_directory_has_its_own_area_and_one_input_size_covers_the_file() {
    use scanna::{PageLimitExceeded, PageLimits};
    let (dir, request) = stack(&[1, 1, 2]);
    let input = dir.path().join("input.tiff");
    let size = input.metadata().unwrap().len();
    let limits = PageLimits {
        pixels: 1024.try_into().unwrap(),
        bytes: size.try_into().unwrap(),
    };
    // Another test changes the process defaults while it receives a duplex scan.
    let preview = ScanPreview::new(|_| {})
        .with_limits(ScanLimits::DEFAULT)
        .with_page_limits(limits);
    let mut delivered = Vec::new();
    let report = scanner::acquire_with_pages(
        request.clone(),
        Arc::default(),
        preview.clone(),
        |i, page| {
            delivered.push((i, page.decoded_bytes()));
        },
    )
    .unwrap();
    assert_eq!(delivered, [(1, 2048), (2, 2048)]);
    assert!(!report.canceled && report.failures.is_empty());
    assert_eq!(
        report.issue.unwrap().page_size_limit(),
        Some(PageLimitExceeded::Pixels(limits.pixels))
    );

    let smaller = PageLimits {
        bytes: (size - 1).try_into().unwrap(),
        ..limits
    };
    let rejected = scanner::acquire(
        request.clone(),
        Arc::default(),
        preview.clone().with_page_limits(smaller),
    )
    .err()
    .unwrap();
    assert_eq!(
        rejected.page_size_limit(),
        Some(PageLimitExceeded::Input(smaller.bytes))
    );
    assert_eq!(rejected.scan_limit(), None);
    let relaxed = PageLimits {
        pixels: 2048.try_into().unwrap(),
        ..limits
    };
    let report =
        scanner::acquire(request, Arc::default(), preview.with_page_limits(relaxed)).unwrap();
    assert_eq!(report.batch.pages.len(), 3);
    assert!(report.issue.is_none());
    assert_eq!(scanna::ImportBatch::from_paths(vec![input]).pages.len(), 3);
}

#[test]
fn page_area_rejects_an_incomplete_color_image_before_reading_its_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.ppm");
    std::fs::write(&path, b"P6\n16 17\n65535\n").unwrap();
    let device = Scanner::from_file(&path).unwrap();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source.request(&device, source.defaults(), false).unwrap();
    let limits = scanna::PageLimits {
        pixels: 271.try_into().unwrap(),
        ..Default::default()
    };
    let events = ScanPreview::new(|_| panic!("No preview on rejection"))
        .with_limits(ScanLimits::DEFAULT)
        .with_page_limits(limits);
    let error = scanner::acquire(request, Arc::default(), events)
        .err()
        .unwrap();
    assert_eq!(
        error.page_size_limit(),
        Some(scanna::PageLimitExceeded::Pixels(limits.pixels))
    );
}

#[test]
fn big_tiff_without_an_extension_checks_both_directories_and_preserves_input_order() {
    use scanna::{ImportBatch, PageLimitExceeded, PageLimits};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("capture");
    {
        let mut writer = TiffEncoder::new_big(std::fs::File::create(&path).unwrap()).unwrap();
        writer
            .write_image::<colortype::Gray8>(3, 2, &[5; 6])
            .unwrap();
        writer
            .write_image::<colortype::Gray8>(4, 2, &[6; 8])
            .unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    let mut sizes = Vec::new();
    let visited = ImportBatch::visit_encoded(&bytes, "Capture", |page| {
        sizes.push(page.dimensions());
        std::ops::ControlFlow::<()>::Continue(())
    })
    .unwrap();
    assert!(visited.is_continue());
    assert_eq!(sizes, [[3, 2], [4, 2]]);
    assert_eq!(
        scanna::Page::from_encoded(&bytes, "Front".into())
            .unwrap()
            .dimensions(),
        [3, 2]
    );
    let device = Scanner::from_file(&path).unwrap();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source.request(&device, source.defaults(), false).unwrap();
    let limits = PageLimits {
        bytes: (bytes.len() as u64).try_into().unwrap(),
        pixels: 6.try_into().unwrap(),
    };
    let events = ScanPreview::new(|_| {})
        .with_limits(ScanLimits::DEFAULT)
        .with_page_limits(limits);
    let result = scanner::acquire(request, Arc::default(), events).unwrap();
    assert_eq!(result.batch.pages.len(), 1);
    assert_eq!(result.batch.pages[0].dimensions(), [3, 2]);
    assert_eq!(
        result.issue.unwrap().page_size_limit(),
        Some(PageLimitExceeded::Pixels(limits.pixels))
    );
}
