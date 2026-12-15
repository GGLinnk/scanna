//! One eSCL response can contain several feeder images.

use super::*;
use scanna::{ImportBatch, SheetSide};
use std::io::Cursor;
use std::ops::ControlFlow;
use tiff::{
    encoder::{TiffEncoder, colortype},
    tags::Tag,
};

fn packet(count: u8) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    {
        let mut writer = TiffEncoder::new(&mut bytes).unwrap();
        for index in 1..=count {
            let mut image = writer.new_image::<colortype::Gray8>(8, 6).unwrap();
            image
                .encoder()
                .write_tag(Tag::ImageDescription, "ScannaGroup=Foreign")
                .unwrap();
            image
                .encoder()
                .write_tag(Tag::Unknown(285), "Scanna duplex back")
                .unwrap();
            image.write_data(&[index; 48]).unwrap();
        }
    }
    bytes.into_inner()
}

fn release(listener: &TcpListener) {
    send(accept(listener, RELEASE), "204 No Content", &[]);
}

#[test]
fn the_visitor_stops_before_a_broken_directory_and_keeps_import_metadata() {
    let mut data = packet(3);
    data.truncate(data.len() - 7);
    let mut decoded = Vec::new();
    let stopped = ImportBatch::visit_encoded(&data, "Source", |page| {
        decoded.push(page);
        if decoded.len() == 2 {
            ControlFlow::Break(2)
        } else {
            ControlFlow::Continue(())
        }
    })
    .unwrap();
    assert_eq!(stopped, ControlFlow::Break(2));
    assert_eq!(decoded[1].group(), Some("Foreign"));
    assert_eq!(decoded[0].sheet_side(), Some(SheetSide::Back));
    assert_eq!(decoded[0].render().unwrap().to_luma8().as_raw(), &[1; 48]);
}

#[test]
fn a_feeder_can_cross_response_boundaries_without_restarting_physical_numbering() {
    let (mut request, server) = serve_document(packet(3), |listener| {
        send(accept(listener, NEXT), "200 OK", &packet(1));
        send(accept(listener, NEXT), "404 Not Found", &[]);
        release(listener);
    });
    request.page_limit = None;
    let mut order = Vec::new();
    let report = scanner::acquire_with_pages(
        request,
        Arc::default(),
        ScanPreview::new(|_| {}),
        |n, page| {
            assert_eq!(page.name(), format!("Scan {n:03}"));
            assert_eq!(page.dpi(), Some([300., 300.]));
            assert_eq!(page.group(), None);
            assert_eq!(
                page.sheet_side(),
                Some(if n % 2 == 1 {
                    SheetSide::Front
                } else {
                    SheetSide::Back
                })
            );
            order.push(page.render().unwrap().to_luma8().get_pixel(0, 0)[0]);
        },
    )
    .unwrap();
    server.join().unwrap();
    assert_eq!(order, [1, 2, 3, 1]);
    assert_eq!(report.delivered, 4);
    assert!(report.issue.is_none() && report.failures.is_empty() && !report.canceled);
}

#[test]
fn a_limit_stops_before_a_damaged_image_while_an_unlimited_job_recovers_the_pair() {
    let mut data = packet(3);
    data.truncate(data.len() - 7);
    for limit in [Some(2), None] {
        let (mut request, server) = serve_document(data.clone(), release);
        request.page_limit = limit;
        let result = scanner::acquire(request, Arc::default(), ScanPreview::new(|_| {})).unwrap();
        server.join().unwrap();
        assert_eq!(result.batch.pages.len(), 2);
        assert!(!result.canceled);
        if limit.is_some() {
            assert!(result.issue.is_none());
        } else {
            assert!(matches!(
                result.issue,
                Some(scanna::ScannerError::Network(NetworkError::Page(_)))
            ));
        }
    }
}

#[test]
fn cancellation_takes_effect_inside_a_single_feeder_response() {
    let (request, server) = serve_document(packet(4), release);
    let flag = Arc::<AtomicBool>::default();
    let stop = Arc::clone(&flag);
    let events = ScanPreview::new(|_| {}).on_page(move |_| stop.store(true, Ordering::Relaxed));
    let report = scanner::acquire(request, flag, events).unwrap();
    server.join().unwrap();
    assert_eq!(report.batch.pages.len(), 1);
    assert!(report.canceled && report.issue.is_none());
}

#[test]
fn the_scan_limit_applies_within_a_multipage_response_and_releases_the_feeder() {
    let (mut request, server) = serve_document(packet(4), release);
    request.page_limit = None;
    let ceiling = scanna::ScanLimits {
        sides: 2.try_into().unwrap(),
        ..Default::default()
    };
    let events = ScanPreview::new(|_| {}).with_limits(ceiling);
    let mut order = Vec::new();
    let report = scanner::acquire_with_pages(request, Arc::default(), events, |_, page| {
        order.push(page.sheet_side().unwrap());
    })
    .unwrap();
    server.join().unwrap();
    assert_eq!(order, [SheetSide::Front, SheetSide::Back]);
    assert_eq!(report.delivered, 2);
    assert!(!report.canceled && report.failures.is_empty());
    assert_eq!(
        report.issue.unwrap().scan_limit(),
        Some(scanna::ScanLimitExceeded::Sides(ceiling.sides))
    );
}

#[test]
fn airscan_rejects_an_oversized_png_before_reading_its_incomplete_pixels() {
    let mut buffer = Cursor::new(Vec::new());
    image::DynamicImage::new_luma16(1024, 513)
        .write_to(&mut buffer, image::ImageFormat::Png)
        .unwrap();
    let mut data = buffer.into_inner();
    let start = data.windows(4).position(|chunk| chunk == b"IDAT").unwrap();
    data.truncate(start + 4);
    assert!(image::load_from_memory(&data).is_err());
    let (request, server) = serve_document(data, release);
    let limit = scanna::ScanLimits {
        mebibytes: 1.try_into().unwrap(),
        ..Default::default()
    };
    let events = ScanPreview::new(|_| panic!("The body is incomplete"))
        .with_limits(limit)
        .on_page(|_| panic!("Unexpected page"));
    let report = scanner::acquire(request, Arc::default(), events).unwrap();
    server.join().unwrap();
    assert!(report.batch.pages.is_empty() && report.batch.failures.is_empty());
    assert_eq!(
        report.issue.unwrap().scan_limit(),
        Some(scanna::ScanLimitExceeded::Decoded(limit.mebibytes))
    );
}

#[test]
fn airscan_counts_one_response_and_checks_the_pixels_in_each_directory() {
    use scanna::{PageLimitExceeded, PageLimits};
    let data = packet(2);
    let size = data.len() as u64;
    for (bytes, pixels, expected) in [
        (
            size - 1,
            48,
            Some(PageLimitExceeded::Input((size - 1).try_into().unwrap())),
        ),
        (
            size,
            47,
            Some(PageLimitExceeded::Pixels(47.try_into().unwrap())),
        ),
        (size, 48, None),
    ] {
        let (mut request, server) = serve_document(data.clone(), release);
        request.page_limit = Some(2);
        let page = PageLimits {
            bytes: bytes.try_into().unwrap(),
            pixels: pixels.try_into().unwrap(),
        };
        let events = ScanPreview::new(|_| {}).with_page_limits(page);
        let report = scanner::acquire(request, Arc::default(), events).unwrap();
        server.join().unwrap();
        assert_eq!(
            report
                .issue
                .as_ref()
                .and_then(scanna::ScannerError::page_size_limit),
            expected
        );
        assert_eq!(
            report.batch.pages.len(),
            if expected.is_some() { 0 } else { 2 }
        );
        assert!(!report.canceled && report.batch.failures.is_empty());
        assert_eq!(report.issue.is_none(), expected.is_none());
    }
}
