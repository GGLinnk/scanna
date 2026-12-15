use scanna::{GroupName, Page, ScanProfile, ScanSeries, Scanner, Source, scanner};
use std::{
    num::NonZeroU32,
    time::{Duration, Instant},
};

fn settings(feeder: bool, interval_seconds: u32) -> (Source, ScanProfile) {
    let device = Scanner::sample();
    let source = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.feeder == feeder)
        .unwrap();
    let profile = ScanProfile {
        request: source.request(&device, source.defaults(), false),
        interval_seconds,
        ..Default::default()
    };
    (source, profile)
}

#[test]
fn finishing_during_delivery_counts_the_last_transfer_once_and_retains_the_original_limit() {
    for feeder in [true, false] {
        let (source, mut profile) = settings(feeder, 30);
        profile.batch.feeder_limit = 5;
        let mut series = if feeder {
            ScanSeries::begin_feeder(&source, profile)
        } else {
            ScanSeries::begin_flatbed(&source, profile, NonZeroU32::new(5))
        }
        .unwrap();
        let now = Instant::now();
        series.record(2);
        assert!(series.finish_capture());
        series.schedule_next(now);
        series.pause(now);
        series.start_transfer();
        assert!(!series.finish_requested());
        series.finish_after_current();
        series.finish_after_current();
        assert!(series.finish_requested());
        assert_eq!(series.captures(), 1);
        assert_eq!(series.completed(), 2);
        assert_eq!(series.remaining(now), None);
        series.record(4);
        assert!(!series.finish_capture());
        series.finish_after_current();
        assert!(!series.finish_capture());
        assert_eq!(series.captures(), 2);
        assert_eq!(series.completed(), 6);
        assert_eq!(series.capture_limit(), NonZeroU32::new(5));
        series.schedule_next(now);
        series.resume(now);
        assert_eq!(series.remaining(now), None);
    }
}

#[test]
fn an_empty_last_poll_leaves_an_open_ended_feeder_disarmed() {
    let (source, mut profile) = settings(true, 0);
    profile.batch.feeder_limit = 0;
    let mut series = ScanSeries::begin_feeder(&source, profile).unwrap();
    let now = Instant::now();
    series.start_transfer();
    series.finish_after_current();
    series.schedule_next(now);
    assert!(series.finish_requested());
    assert_eq!(series.capture_limit(), None);
    assert_eq!(series.batches(), Some(0));
    assert_eq!(series.completed(), 0);
    assert_eq!(series.remaining(now), None);
}

#[test]
fn the_scan_limit_counts_two_spreads_even_when_cleanup_removes_one() {
    let (source, profile) = settings(false, 5);
    let mut series = ScanSeries::begin_flatbed(&source, profile, NonZeroU32::new(2)).unwrap();
    let now = Instant::now();
    series.record(2);
    assert!(series.finish_capture());
    assert_eq!(series.captures(), 1);
    assert_eq!(series.batches(), None);
    assert_eq!(series.capture_limit(), NonZeroU32::new(2));
    series.schedule_next(now);
    series.start_transfer();
    assert_eq!(series.remaining(now), None);
    series.record(0);
    assert!(!series.finish_capture());
    series.schedule_next(now);
    assert_eq!(series.remaining(now), None);
    assert!(!series.finish_capture());
    assert_eq!(series.captures(), 2);
    assert_eq!(series.completed(), 2);
}

#[test]
fn a_pause_preserves_fractional_seconds_and_a_single_step_stays_paused() {
    let (source, profile) = settings(false, 5);
    let mut series = ScanSeries::begin(&source, profile).unwrap();
    let now = Instant::now();
    series.schedule_next(now);
    series.pause(now + Duration::from_millis(1250));
    let later = now + Duration::from_secs(60);
    assert_eq!(series.remaining(later), Some(Duration::from_millis(3750)));
    series.resume(later);
    assert_eq!(
        series.remaining(later + Duration::from_millis(3749)),
        Some(Duration::from_millis(1))
    );
    assert_eq!(
        series.remaining(later + Duration::from_secs(4)),
        Some(Duration::ZERO)
    );
    series.pause(later + Duration::from_secs(4));
    series.start_transfer();
    assert!(series.finish_capture());
    series.schedule_next(later + Duration::from_secs(6));
    assert!(series.paused());
    assert_eq!(
        series.remaining(later + Duration::from_secs(60)),
        Some(Duration::from_secs(5))
    );
}

#[test]
fn polling_an_empty_tray_cannot_exhaust_the_batch_limit() {
    let (source, mut profile) = settings(true, 0);
    profile.batch.feeder_limit = 1;
    let mut series = ScanSeries::begin_feeder(&source, profile).unwrap();
    let now = Instant::now();
    series.schedule_next(now);
    series.pause(now);
    assert_eq!(series.remaining(now), Some(Duration::from_secs(1)));
    assert_eq!(series.batches(), Some(0));
    series.start_transfer();
    series.schedule_next(now);
    assert!(series.paused());
    series.resume(now);
    assert!(!series.finish_batch());
    assert_eq!(series.batches(), Some(1));
    assert_eq!(series.remaining(now), None);
}

#[test]
fn group_changes_keep_the_profile_timer_and_completed_regions_intact() {
    let (source, mut profile) = settings(false, 10);
    profile.group = "First".into();
    profile.regions = Page::BOOK_SPREAD.to_vec();
    let mut series = ScanSeries::begin(&source, profile.clone()).unwrap();
    let page = Page::from_image(image::DynamicImage::new_luma8(80, 60), "Book".into()).unwrap();
    let mut pages = series.profile().process(vec![page.clone()]).unwrap();
    series.tag(&mut pages);
    series.record(pages.len());
    assert!(series.finish_capture());
    let now = Instant::now();
    series.schedule_next(now);
    series.pause(now + Duration::from_secs(3));
    series.set_group(GroupName::new("   Café au lait  "));
    assert_eq!(series.group(), GroupName::new("Café au lait"));
    assert_eq!(series.captures(), 1);
    assert_eq!(series.completed(), 2);
    assert_eq!(series.remaining(now), Some(Duration::from_secs(7)));
    assert!(series.paused());
    let mut expected = profile.clone();
    expected.group = "Café au lait".into();
    assert_eq!(series.profile(), &expected);
    series
        .profile()
        .process_into(vec![page.clone()], &mut pages)
        .unwrap();
    series.set_group(None);
    series
        .profile()
        .process_into(vec![page], &mut pages)
        .unwrap();
    assert_eq!(profile.group, "First");
    assert_eq!(
        pages.iter().map(Page::group).collect::<Vec<_>>(),
        [
            Some("First"),
            Some("First"),
            Some("Café au lait"),
            Some("Café au lait"),
            None,
            None
        ]
    );
    assert!(pages.iter().all(|page| page.dimensions() == [40, 60]));
}

#[test]
fn a_new_group_survives_an_empty_feeder_poll_and_applies_to_both_faces() {
    let device = Scanner::sample();
    let source = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.duplex)
        .unwrap();
    let mut request = source.request(&device, source.defaults(), false).unwrap();
    request.page_limit = Some(2);
    let mut profile = ScanProfile {
        request: Some(request),
        interval_seconds: 5,
        ..Default::default()
    };
    profile.batch.feeder_limit = 2;
    let mut series = ScanSeries::begin_feeder(&source, profile).unwrap();
    assert!(series.finish_batch());
    let now = Instant::now();
    series.schedule_next(now);
    series.set_group(GroupName::new("Second batch"));
    assert!(!series.paused());
    series.start_transfer();
    series.schedule_next(now);
    assert_eq!(series.batches(), Some(1));
    let report = series
        .profile()
        .acquire(Default::default(), scanna::ScanPreview::new(|_| {}))
        .unwrap();
    let pages = series.profile().process(report.batch.pages).unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].name(), "Sheet 1 · Front");
    assert_eq!(pages[1].name(), "Sheet 1 · Back");
    assert!(pages.iter().all(|p| p.group() == Some("Second batch")));
    assert!(!series.finish_batch());
}

#[test]
fn a_manual_flatbed_series_has_no_countdown_or_implicit_limit() {
    let (source, mut profile) = settings(false, 0);
    profile.batch.feeder_limit = 1;
    let mut series = ScanSeries::begin(&source, profile.clone()).unwrap();
    assert_eq!(series.capture_limit(), None);
    assert!(!series.finish_batch());
    assert_eq!(series.captures(), 0);
    let now = Instant::now();
    series.schedule_next(now);
    series.pause(now);
    assert!(!series.paused());
    assert_eq!(series.remaining(now), None);
    assert!(series.finish_capture());
    profile.request.as_mut().unwrap().preview = true;
    assert!(ScanSeries::begin(&source, profile).is_none());
}

#[test]
fn a_stale_duplex_request_cannot_be_replayed_on_a_flatbed() {
    let (source, mut profile) = settings(false, 0);
    profile.request.as_mut().unwrap().feeder_duplex = Some(true);
    assert!(ScanSeries::begin(&source, profile).is_none());
}

#[test]
fn recounting_views_tracks_membership_across_splits_and_source_edits() {
    let (source, profile) = settings(false, 5);
    let mut series = ScanSeries::begin(&source, profile.clone()).unwrap();
    let other = ScanSeries::begin(&source, profile).unwrap();
    let mut page =
        scanna::Page::from_image(image::DynamicImage::new_luma8(40, 30), "Book".into()).unwrap();
    let mut document = vec![page.clone()];
    other.tag(&mut document);
    series.tag(std::slice::from_mut(&mut page));
    series.record(1);
    assert!(series.finish_capture());
    document.extend(
        page.regions(&[[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]])
            .unwrap(),
    );
    for page in &mut document {
        page.set_group("New group");
    }
    series.recount(&document);
    assert_eq!(series.completed(), 2);
    series.recount(&document[..1]);
    assert_eq!(series.completed(), 0);
    assert_eq!(series.captures(), 1);
    assert!(other.contains(&document[0]));
}

#[test]
fn the_group_choice_survives_profile_storage_and_all_crops_without_authorizing_disclosure() {
    use scanna::{CaptureGroup, ProfileStore};
    let (source, mut profile) = settings(false, 12);
    profile.regions = Page::BOOK_SPREAD.to_vec();
    profile.cleanup.brightness = 5;
    let mut original =
        Page::from_image(image::DynamicImage::new_luma8(80, 60), "Book".into()).unwrap();
    original.set_group("Original");
    let mut session = ScanSeries::begin(&source, profile.clone()).unwrap();
    let mut kept = Vec::new();
    let now = Instant::now();
    session.schedule_next(now);
    session.pause(now + Duration::from_secs(3));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    for (choice, expected) in [
        (CaptureGroup::FromSource, Some("Original")),
        (
            CaptureGroup::Named(GroupName::new("Café, Lyon").unwrap()),
            Some("Café, Lyon"),
        ),
        (CaptureGroup::Ungrouped, None),
        (CaptureGroup::FromSource, Some("Original")),
    ] {
        if choice == CaptureGroup::Ungrouped {
            session.set_group(None);
        } else {
            session.set_capture_group(choice);
        }
        let mut store = ProfileStore::default();
        store
            .profiles
            .insert("Book".into(), session.profile().clone());
        store.save(&path).unwrap();
        let saved = ProfileStore::load(&path).unwrap();
        let active = &saved.profiles["Book"];
        assert_eq!(active.capture_group(), choice);
        let views = active.process(vec![original.clone()]).unwrap();
        assert_eq!(views.len(), 2);
        for view in &views {
            assert_eq!(view.group(), expected);
            assert_eq!(view.tiff_group(), None);
        }
        kept.extend(views);
    }
    assert!(session.paused());
    assert_eq!(session.remaining(now), Some(Duration::from_secs(9)));
    assert_eq!(profile.capture_group(), CaptureGroup::FromSource);
    assert_eq!(original.group(), Some("Original"));
    assert_eq!(kept[2].group(), Some("Café, Lyon"));
    assert_eq!(kept[4].group(), None);
}
