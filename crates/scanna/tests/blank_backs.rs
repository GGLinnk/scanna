//! Blank backs are physical sides. Blank crops and blank fronts stay in the document.

use image::{DynamicImage, GrayImage, Luma, Rgba, RgbaImage};
use scanna::{
    Acquisition, Document, DuplexBack, Page, PageSelection, ScanPreview, ScanProfile, ScanTarget,
    Scanner, ScannerError, SheetSide, scanner,
};
use std::sync::{Arc, mpsc};

fn mixed() -> ScanProfile {
    let scanner = Scanner::sample();
    let source = scanner::sources(&scanner)
        .unwrap()
        .into_iter()
        .find(|s| s.id == "duplex-mixed")
        .unwrap();
    assert!(source.duplex && source.feeder);
    ScanProfile {
        request: source.request(&scanner, source.defaults(), false),
        group: "Records".into(),
        ..ScanProfile::default()
    }
}

fn white() -> Page {
    Page::from_image(
        GrayImage::from_pixel(24, 12, Luma([255])).into(),
        "Paper".into(),
    )
    .unwrap()
}

#[test]
fn the_original_snapshot_decides_even_when_a_printed_back_has_a_blank_crop() {
    let mut image = RgbaImage::from_pixel(240, 120, Rgba([0, 0, 0, 0]));
    let transparent = Page::from_image(image.clone().into(), "Transparent".into()).unwrap();
    assert!(transparent.source_is_blank());
    for x in 0..8 {
        image.put_pixel(x, 0, Rgba([7, 32, 90, 255]));
    }
    let mut marked = Page::from_image(image.into(), "Printed".into()).unwrap();
    marked
        .set_areas(&[[0.5, 0., 1., 1.]], Default::default())
        .unwrap();
    marked.rotate_half_turn();
    assert!(!marked.source_is_blank());
    for view in marked.output_views() {
        assert!(!view.source_is_blank());
        assert!(
            view.render()
                .unwrap()
                .to_rgba8()
                .pixels()
                .all(|p| p[3] == 0)
        );
    }
    let paper = image::ImageBuffer::from_pixel(120, 100, image::Luma([u16::MAX]));
    let white16 = Page::from_image(DynamicImage::ImageLuma16(paper), "White".into()).unwrap();
    assert!(white16.source_is_blank());
    let pages = [
        white(),
        transparent,
        white(),
        marked,
        white(),
        white16,
        white(),
    ];
    let all = PageSelection::all(&pages).unwrap();
    assert!(all.blank_backs(&pages).unwrap().eq([1, 5]));
    let selection: PageSelection = "7,3,2,6-7".parse().unwrap();
    assert!(selection.blank_backs(&pages).unwrap().eq([2, 6]));
    assert!(selection.blank_backs(&pages[..6]).is_err());
    assert!(selection.blank_backs(&[]).is_err());
}

#[test]
fn each_transfer_counts_all_faces_before_skipping_backs_and_splitting_spreads() {
    let mut profile = mixed();
    profile.regions = Page::BOOK_SPREAD.to_vec();
    for _ in 0..2 {
        let (send, receive) = mpsc::channel();
        let events = ScanPreview::new(|_| {}).on_page(move |page| send.send(page.clone()).unwrap());
        let mut report = profile
            .acquire_with_back_side(DuplexBack::Rotate180, Arc::default(), events)
            .unwrap();
        let original: Vec<_> = receive.try_iter().collect();
        assert_eq!(original.len(), 8);
        assert!(
            original
                .iter()
                .filter_map(Page::sheet_side)
                .eq([SheetSide::Front, SheetSide::Back].repeat(4))
        );
        assert!(
            original
                .iter()
                .map(Page::source_is_blank)
                .eq([false, true, true, false, true, true, false, false])
        );
        assert_eq!(report.skip_blank_backs(), 2);
        assert_eq!(report.skip_blank_backs(), 0);
        let pages = report.batch.pages;
        assert_eq!(pages.len(), 6);
        for (page, index) in pages.iter().zip([0, 2, 3, 4, 6, 7]) {
            assert!(page.same_view(&original[index]));
        }
        let views = profile.process(pages).unwrap();
        assert_eq!(views.len(), 12);
        assert!(views.iter().all(|page| page.group() == Some("Records")));
        assert!(views[2].source_is_blank() && views[6].source_is_blank());
        let all = PageSelection::all(&views).unwrap();
        assert!(
            all.side_indices(&views, SheetSide::Back)
                .unwrap()
                .eq([4, 5, 10, 11])
        );
        assert_eq!(all.blank_backs(&views).unwrap().count(), 0);
        assert!(views[4].name().starts_with("Sheet 2 · Back"));
    }
}

#[test]
fn changing_order_inserting_or_rescanning_does_not_change_the_sides_of_other_pages() {
    use SheetSide::{Back, Front};
    let mut profile = mixed();
    profile.cleanup.mirror = true;
    let report = profile
        .acquire(Arc::default(), ScanPreview::new(|_| {}))
        .unwrap();
    let mut pages = profile.process(report.batch.pages).unwrap();
    pages.swap(0, 3);
    pages.insert(1, white());
    pages.remove(5);
    let all = PageSelection::all(&pages).unwrap();
    assert!(!all.record_sides(&mut pages).unwrap());
    assert_eq!(pages[1].sheet_side(), None);
    assert!(all.side_indices(&pages, Front).unwrap().eq([3, 4, 6]));
    assert!(all.side_indices(&pages, Back).unwrap().eq([0, 2, 5, 7]));
    assert!(all.blank_backs(&pages).unwrap().eq([2, 5]));
    let mut document = Document::default();
    document.append(pages);
    let target = ScanTarget::rescan(&document, "1".parse().unwrap()).unwrap();
    let saved = target.apply(&mut document, &[white()]).unwrap();
    assert_eq!(saved[0].sheet_side(), Some(Back));
    assert_eq!(saved[0].group(), Some("Records"));
    let pages = document.pages();
    let group = PageSelection::for_group(pages, "Records").unwrap();
    assert!(group.blank_backs(pages).unwrap().eq([0, 2, 5]));
    assert_eq!(
        group.for_side(pages, Back).unwrap().unwrap().to_string(),
        "1, 3, 6, 8"
    );
    let original = pages.to_vec();
    let mut rotated = original.clone();
    DuplexBack::Rotate180.apply(&mut rotated);
    assert_eq!(document.rotate_backs(&group).unwrap(), 4);
    for (index, page) in document.pages().iter().enumerate() {
        assert!(page.same_view(&rotated[index]));
        assert_eq!(
            page.same_view(&original[index]),
            !matches!(index, 0 | 2 | 5 | 7)
        );
    }
}

#[test]
fn missing_bounds_never_partially_record_a_side_or_reinterpret_an_insert() {
    let mut pages = vec![white(); 6];
    let choice: PageSelection = "2,4,6".parse().unwrap();
    assert!(choice.record_sides(&mut pages[..5]).is_err());
    assert!(pages.iter().all(|page| page.sheet_side().is_none()));
    assert!(choice.record_sides(&mut pages).unwrap());
    let all = PageSelection::all(&pages).unwrap();
    assert!(all.blank_backs(&pages).unwrap().eq([3]));
    let inserts: PageSelection = "1,3,5".parse().unwrap();
    assert!(inserts.blank_backs(&pages).unwrap().eq([2]));
    assert!(choice.side_indices(&pages[..5], SheetSide::Front).is_err());
    let front: PageSelection = "6".parse().unwrap();
    assert!(front.for_side(&pages, SheetSide::Back).unwrap().is_none());
    assert_eq!(front.rotate_backs(&mut pages).unwrap(), 0);
    let back: PageSelection = "4".parse().unwrap();
    assert_eq!(back.rotate_backs(&mut pages).unwrap(), 1);
}

#[test]
fn partial_transfers_never_discard_a_completed_back() {
    let mut report = Acquisition::default();
    report.batch.pages = vec![white(); 3];
    assert_eq!(report.skip_blank_backs(), 0);
    report.batch.pages.push(white());
    report.canceled = true;
    assert_eq!(report.skip_blank_backs(), 0);
    report.canceled = false;
    report.issue = Some(ScannerError::Interrupted);
    assert_eq!(report.skip_blank_backs(), 0);
    report.issue = None;
    report.batch.failures.push((
        "missing".into(),
        scanna::DocumentError::InvalidPreviewRegion,
    ));
    assert_eq!(report.skip_blank_backs(), 0);
    assert_eq!(report.batch.pages.len(), 4);
    report.batch.failures.clear();
    assert_eq!(report.skip_blank_backs(), 2);
    assert_eq!(report.batch.pages.len(), 2);
}
