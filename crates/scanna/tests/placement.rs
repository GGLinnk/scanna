//! Exercise scan placement independently of drivers and file output.

use scanna::{Document, Page, ScanProfile, ScanTarget, ScanTargetError, Scanner, scanner};
use std::num::NonZeroUsize;

fn page(name: &str) -> Page {
    Page::from_image(image::DynamicImage::new_luma8(8, 8), name.into()).unwrap()
}

fn document() -> Document {
    let mut document = Document::default();
    document.append(["A", "B", "C"].map(page).into());
    document.assign_group(&[1], "Travel");
    document
}

#[test]
fn inserting_multiple_areas_or_faces_preserves_order_at_each_position() {
    for number in 1..=3 {
        let mut book = document();
        let target = ScanTarget::insert_after(&book, number.to_string().parse().unwrap()).unwrap();
        let scans = ["X", "Y", "Z"].map(page);
        let mut expected = book.pages().to_vec();
        expected.splice(number..number, scans.clone());
        let added = target.apply(&mut book, &scans).unwrap();
        assert_eq!(
            added.iter().map(Page::name).collect::<Vec<_>>(),
            ["X", "Y", "Z"]
        );
        assert_eq!(book.selection(), Some(number));
        assert_eq!(book.pages().len(), 6);
        assert!(
            book.pages()
                .iter()
                .zip(expected)
                .all(|(a, b)| a.same_view(&b))
        );
    }
}

#[test]
fn replacing_a_page_tracks_the_captured_view_and_preserves_its_group() {
    let mut book = document();
    let target = ScanTarget::rescan(&book, "2".parse().unwrap()).unwrap();
    book.select(2);
    let mut replacement = page("New scan");
    replacement.set_group("Inbox");
    let committed = target
        .apply(&mut book, std::slice::from_ref(&replacement))
        .unwrap();
    assert_eq!(committed.len(), 1);
    assert_eq!(committed[0].group(), Some("Travel"));
    assert_eq!(replacement.group(), Some("Inbox"));
    assert_eq!(book.selection(), Some(1));
    assert_eq!(book.pages().len(), 3);
    assert_eq!(book.page().unwrap().name(), "New scan");
    assert!(matches!(
        target.apply(&mut book, &[page("Other")]),
        Err(ScanTargetError::PageChanged)
    ));
}

#[test]
fn missing_ambiguous_or_stale_targets_cannot_change_the_document() {
    let mut book = document();
    assert!(matches!(
        ScanTarget::rescan(&book, "4".parse().unwrap()),
        Err(ScanTargetError::MissingPage { count: 3 })
    ));
    let target = ScanTarget::rescan(&book, "2".parse().unwrap()).unwrap();
    let insert = ScanTarget::insert_after(&book, "2".parse().unwrap()).unwrap();
    assert!(matches!(
        target.apply(&mut book, &[]),
        Err(ScanTargetError::EmptyScan)
    ));
    assert!(matches!(
        target.apply(&mut book, &[page("a"), page("b")]),
        Err(ScanTargetError::MultiplePages { count: 2 })
    ));
    assert_eq!(book.selection(), Some(0));
    book.assign_group(&[1], "Changed");
    for pending in [target, insert] {
        assert!(matches!(
            pending.apply(&mut book, &[page("X")]),
            Err(ScanTargetError::PageChanged)
        ));
        assert_eq!(book.pages().len(), 3);
        assert_eq!(book.pages()[1].group(), Some("Changed"));
        assert_eq!(book.pages()[1].name(), "B");
    }
}

#[test]
fn only_rescans_limit_the_source_and_choose_one_area() {
    let book = document();
    let target = ScanTarget::rescan(&book, "2".parse().unwrap()).unwrap();
    let insert = ScanTarget::insert_after(&book, "2".parse().unwrap()).unwrap();
    let device = Scanner::sample();
    let areas = vec![[0., 0., 0.25, 1.], [0.25, 0., 1., 1.]];
    let mut paths = Vec::new();
    for source in scanner::sources(&device).unwrap() {
        let profile = ScanProfile {
            request: source.request(&device, source.defaults(), false),
            regions: areas.clone(),
            group: "Incoming".into(),
            ..Default::default()
        };
        paths.push(profile.request.as_ref().unwrap().feeder_duplex);
        assert_eq!(insert.prepare(&profile, None).unwrap(), profile);
        assert!(matches!(
            insert.prepare(&profile, NonZeroUsize::new(1)),
            Err(ScanTargetError::UnexpectedRegion)
        ));
        for choice in [None, NonZeroUsize::new(3)] {
            assert!(matches!(
                target.prepare(&profile, choice),
                Err(ScanTargetError::Region { count: 2 })
            ));
        }
        let result = target.prepare(&profile, NonZeroUsize::new(2));
        if source.duplex {
            assert!(matches!(result, Err(ScanTargetError::Duplex)));
        } else {
            let capture = result.unwrap();
            assert_eq!(capture.regions, [areas[1]]);
            assert_eq!(capture.group, "Travel");
            assert_eq!(
                capture.request.unwrap().page_limit,
                source.feeder.then_some(1)
            );
        }
        assert_eq!(profile.regions, areas);
        assert_eq!(profile.group, "Incoming");
        assert_eq!(profile.request.unwrap().page_limit, None);
    }
    for source in [None, Some(false), Some(true)] {
        assert!(paths.contains(&source));
    }
}
