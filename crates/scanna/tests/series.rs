use scanna::{ScanProfile, ScanSeries, Scanner, Source, scanner};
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
