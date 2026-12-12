//! Orientation follows physical sheet order before a page can disappear or split.

use scanna::{
    DuplexBack, Page, ScanHandle, ScanPreview, ScanProfile, Scanner, ScannerError, scanner,
};
use std::sync::{Arc, mpsc};

fn profile(source: &str) -> ScanProfile {
    let device = Scanner::sample();
    let source = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|s| s.id == source)
        .unwrap();
    ScanProfile {
        request: source.request(&device, source.defaults(), false),
        group: "Letters".into(),
        ..ScanProfile::default()
    }
}

#[test]
fn the_callback_and_completed_batch_share_each_corrected_back_before_framing() {
    let mut profile = profile("duplex");
    profile.regions = Page::BOOK_SPREAD.to_vec();
    let original = profile
        .acquire(Arc::default(), ScanPreview::new(|_| {}))
        .unwrap();
    for _ in 0..2 {
        let (send, receive) = mpsc::channel();
        let events = ScanPreview::new(|_| {}).on_page(move |page| send.send(page.clone()).unwrap());
        let report = profile
            .acquire_with_back_side(DuplexBack::Rotate180, Arc::default(), events)
            .unwrap();
        assert!(report.issue.is_none());
        let pages = report.batch.pages;
        assert_eq!(pages.len(), 4);
        for page in &pages {
            assert!(receive.try_recv().unwrap().same_view(page));
        }
        assert!(receive.try_recv().is_err());
        let views = profile.process(pages).unwrap();
        assert_eq!(views.len(), 8);
        for (index, source) in original.batch.pages.iter().enumerate() {
            let raw = source.render().unwrap();
            let expected = if index % 2 == 0 { raw } else { raw.rotate180() };
            for side in 0..2 {
                let view = &views[index * 2 + side];
                assert_eq!(view.name(), format!("{} · {}", source.name(), side + 1));
                assert_eq!(view.group(), Some("Letters"));
                assert_eq!(view.dpi(), source.dpi());
                assert_eq!(
                    view.render().unwrap(),
                    expected.crop_imm(side as u32 * 660, 0, 660, 820)
                );
            }
        }
    }
}

#[test]
fn the_confirmed_back_survives_an_interrupted_observer() {
    let profile = profile("duplex");
    let (send, receive) = mpsc::channel();
    let events = ScanPreview::new(|_| {}).on_page(move |page| {
        send.send(page.clone()).unwrap();
        assert!(!page.name().ends_with("Back"), "stop after the first pair");
    });
    let (send, report) = mpsc::channel();
    let handle = ScanHandle::start_profile_with_back_side(
        profile,
        DuplexBack::Rotate180,
        events,
        move |r| {
            send.send(r).unwrap();
        },
    )
    .unwrap();
    let report = report
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap()
        .unwrap();
    assert!(matches!(report.issue, Some(ScannerError::Interrupted)));
    assert_eq!(handle.received(), 2);
    assert_eq!(report.batch.pages.len(), 2);
    for page in report.batch.pages {
        assert!(page.same_view(&receive.try_recv().unwrap()));
    }
}

#[test]
fn a_blank_front_and_a_last_unmatched_front_do_not_change_pairing() {
    let mut pages = Vec::new();
    for value in [255, 31, 51, 79, 91] {
        let raster = image::GrayImage::from_fn(11, 6, |x, y| {
            image::Luma([if x == 0 && y == 0 { value } else { 255 }])
        });
        pages.push(
            Page::from_image(image::DynamicImage::ImageLuma8(raster), value.to_string()).unwrap(),
        );
    }
    let raw = pages.clone();
    DuplexBack::Rotate180.apply(&mut pages);
    let mut profile = ScanProfile::default();
    profile.cleanup.skip_blank = true;
    let kept = profile.process(pages).unwrap();
    assert_eq!(kept.len(), 4);
    for (i, page) in kept.iter().enumerate() {
        let image = raw[i + 1].render().unwrap();
        let expected = if i % 2 == 0 { image.rotate180() } else { image };
        assert_eq!(page.render().unwrap().to_luma8(), expected.to_luma8());
    }
}

#[test]
fn the_last_missing_page_rejects_the_entire_selection_before_any_back_is_turned() {
    let source = Page::from_image(image::DynamicImage::new_luma8(3, 5), "Sheet".into()).unwrap();
    let mut document = scanna::Document::default();
    document.append(vec![source.clone(); 5]);
    document.select(3);
    assert!(document.rotate_backs(&"1-4,6".parse().unwrap()).is_err());
    assert!(document.pages().iter().all(|p| p.same_view(&source)));
    assert_eq!(
        document
            .rotate_backs(&"5,3-4,2,2".parse().unwrap())
            .unwrap(),
        2
    );
    for (index, page) in document.pages().iter().enumerate() {
        assert_eq!(page.same_view(&source), !matches!(index, 2 | 4));
    }
    assert_eq!(document.selection(), Some(3));
}

#[test]
fn a_duplex_correction_never_starts_a_flatbed_or_simplex_scan() {
    for input in ["platen", "adf"] {
        let preview = ScanPreview::new(|_| panic!("unexpected preview"))
            .on_page(|_| panic!("unexpected page"));
        assert!(matches!(
            profile(input).acquire_with_back_side(DuplexBack::Rotate180, Arc::default(), preview),
            Err(ScannerError::SourceMissing)
        ));
    }
}
