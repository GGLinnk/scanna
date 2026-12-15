use super::{
    DriverTimeouts, ScannerError, exclusive, query, stuck_driver_threads, transfer::transfer,
};
use crate::{
    Acquisition, DuplexBack, ImportBatch, Page, ScanPreview, SheetSide,
    scanner::acquisition::Reservation,
};
use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

static BLOCKED_CASE: Mutex<()> = Mutex::new(());
const LIMIT: Duration = Duration::from_secs(5);
// Allow for thread startup and scheduling between polls on loaded hosts.
const IDLE: Duration = Duration::from_secs(1);
const GRACE: Duration = Duration::from_millis(75);

fn page(name: &str) -> Page {
    let image = image::GrayImage::from_fn(24, 12, |x, y| image::Luma([(x + y) as u8]));
    Page::from_image(image.into(), name.to_owned()).unwrap()
}

fn driver_case() -> MutexGuard<'static, ()> {
    // A previous assertion can unwind while a timed-out worker is still returning.
    let case = BLOCKED_CASE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    wait_for_count(0);
    case
}

fn wait_for_count(count: usize) {
    let start = Instant::now();
    while stuck_driver_threads() != count {
        assert!(start.elapsed() < LIMIT, "Expected {count} blocked calls");
        thread::yield_now();
    }
}

#[test]
fn discovery_reports_only_unreturned_calls_and_releases_each_device_in_order() {
    let _case = driver_case();
    let mut releases = Vec::new();
    for (index, id) in ["blocked-a", "blocked-b"].into_iter().enumerate() {
        let reservation = Reservation::claim(id).unwrap();
        let (release, wait) = mpsc::channel();
        let started = Instant::now();
        let result = query("read sources", IDLE, move |_| {
            let _reservation = reservation;
            wait.recv_timeout(LIMIT).unwrap();
            Ok(42)
        });
        assert!(started.elapsed() >= IDLE);
        assert!(matches!(
            result,
            Err(ScannerError::DriverBlocked {
                action: "read sources"
            })
        ));
        assert!(matches!(Reservation::claim(id), Err(ScannerError::Busy)));
        releases.push((id, release));
        assert_eq!(stuck_driver_threads(), index + 1);
    }
    while let Some((id, release)) = releases.pop() {
        release.send(()).unwrap();
        wait_for_count(releases.len());
        assert!(Reservation::claim(id).is_ok());
    }
    assert_eq!(
        query("read sources", Duration::ZERO, |deadline| {
            assert!(deadline.is_none());
            Ok(42)
        })
        .unwrap(),
        42
    );
    assert_eq!(stuck_driver_threads(), 0);
}

#[test]
fn stalled_duplex_keeps_both_faces_and_cannot_reach_the_caller_again() {
    let _case = driver_case();
    let (release, wait) = mpsc::channel();
    let (late, returned) = mpsc::channel();
    let observed = Arc::<AtomicUsize>::default();
    let count = observed.clone();
    let owner = thread::current().id();
    let mut preview =
        ScanPreview::new(|_| panic!("Late frame reached the caller")).on_page(move |_| {
            assert_eq!(thread::current().id(), owner);
            count.fetch_add(1, Ordering::Relaxed);
        });
    preview.duplex_back = Some(DuplexBack::Rotate180);
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let report = transfer(&cancel, preview, IDLE, GRACE, move |stop, events| {
        let mut batch = ImportBatch::default();
        for name in ["Front", "Back"] {
            events.accept(&mut batch, page(name)).unwrap();
        }
        wait.recv_timeout(LIMIT).unwrap();
        assert!(stop.load(Ordering::Acquire));
        events.accept(&mut batch, page("Late")).unwrap();
        events.update(|| Some((image::RgbaImage::new(1, 1), [1, 1])));
        late.send(events).unwrap();
        Ok(Acquisition::default())
    })
    .unwrap();
    assert!((IDLE + GRACE..LIMIT).contains(&started.elapsed()));
    assert!(matches!(
        report.issue,
        Some(ScannerError::DriverBlocked { .. })
    ));
    assert!(!report.canceled && !cancel.load(Ordering::Relaxed));
    assert_eq!(report.batch.pages.len(), 2);
    let pages = &report.batch.pages;
    assert_eq!(pages[0].sheet_side(), Some(SheetSide::Front));
    assert_eq!(pages[1].sheet_side(), Some(SheetSide::Back));
    assert_eq!(
        pages[1].preview(),
        image::imageops::rotate180(&pages[0].preview())
    );
    assert_eq!(stuck_driver_threads(), 1);
    release.send(()).unwrap();
    let retained = returned.recv_timeout(LIMIT).unwrap();
    wait_for_count(0);
    retained
        .accept(&mut ImportBatch::default(), page("Released"))
        .unwrap();
    assert_eq!(observed.load(Ordering::Relaxed), 2);
    assert_eq!(pages[1].render().unwrap().width(), 24);
}

#[test]
fn an_ignored_stop_holds_the_device_until_the_driver_returns() {
    let _case = driver_case();
    let cancel = Arc::<AtomicBool>::default();
    let clicked = cancel.clone();
    let (release, wait) = mpsc::channel();
    let reservation = Reservation::claim("cancel-and-retry").unwrap();
    let preview = ScanPreview::new(|_| {}).on_page(move |_| clicked.store(true, Ordering::Release));
    let report = super::acquire(reservation, &cancel, preview, move |stop, events| {
        events
            .accept(&mut ImportBatch::default(), page("Received"))
            .unwrap();
        assert!(stop.load(Ordering::Acquire));
        wait.recv_timeout(LIMIT).unwrap();
        Ok(Acquisition::default())
    })
    .unwrap();
    assert!(report.canceled);
    assert!(matches!(
        report.issue,
        Some(ScannerError::DriverBlocked { .. })
    ));
    assert_eq!(report.batch.pages.len(), 1);
    assert!(matches!(
        Reservation::claim("cancel-and-retry"),
        Err(ScannerError::Busy)
    ));
    assert_eq!(stuck_driver_threads(), 1);
    release.send(()).unwrap();
    wait_for_count(0);
    assert!(Reservation::claim("cancel-and-retry").is_ok());
}

#[test]
fn cooperative_timeout_differs_from_cancel_and_a_waiting_consumer_is_not_idle() {
    let _case = driver_case();
    let cancel = AtomicBool::new(false);
    let slow = ScanPreview::new(|_| {}).on_page(|_| thread::sleep(IDLE + GRACE));
    let report = transfer(&cancel, slow, IDLE, GRACE, |stop, events| {
        events
            .accept(&mut ImportBatch::default(), page("Slow observer"))
            .unwrap();
        assert!(!stop.load(Ordering::Acquire));
        Ok(Acquisition::default())
    })
    .unwrap();
    assert!(report.issue.is_none() && !report.canceled);
    assert_eq!(report.batch.pages.len(), 1);

    let preview = ScanPreview::new(|_| {});
    let started = Instant::now();
    let report = transfer(&cancel, preview, IDLE, LIMIT, |stop, events| {
        let start = Instant::now();
        while !stop.load(Ordering::Acquire) {
            assert!(start.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(5));
        }
        events
            .accept(&mut ImportBatch::default(), page("Final"))
            .unwrap();
        Ok(Acquisition {
            canceled: true,
            ..Default::default()
        })
    })
    .unwrap();
    assert!((IDLE..LIMIT).contains(&started.elapsed()));
    assert!(matches!(report.issue, Some(ScannerError::DriverIdle)));
    assert!(!report.canceled);
    assert_eq!(report.batch.pages.len(), 1);
    assert!(!cancel.load(Ordering::Relaxed));
}

#[test]
fn direct_input_renews_the_deadline_even_if_no_preview_can_be_drawn() {
    let _case = driver_case();
    let report = transfer(
        &AtomicBool::new(false),
        ScanPreview::new(|_| panic!("No image")),
        IDLE,
        GRACE,
        |stop, events| {
            // Keep the driver active across two full idle windows, regardless of timer granularity.
            let started = Instant::now();
            while started.elapsed() < IDLE + IDLE {
                events.update(|| None);
                thread::sleep(super::defaults::POLL);
                assert!(!stop.load(Ordering::Acquire));
            }
            events
                .accept(&mut ImportBatch::default(), page("Complete"))
                .unwrap();
            Ok(Acquisition::default())
        },
    )
    .unwrap();
    assert!(report.issue.is_none(), "{:?}", report.issue);
    assert_eq!(report.batch.pages.len(), 1);
}

#[test]
fn manual_cancellation_reaches_a_driver_even_with_no_idle_deadline() {
    let cancel = Arc::<AtomicBool>::default();
    let clicked = cancel.clone();
    let report = transfer(
        &cancel,
        ScanPreview::new(|_| {}),
        Duration::ZERO,
        LIMIT,
        move |stop, _| {
            thread::sleep(IDLE);
            assert!(!stop.load(Ordering::Acquire));
            clicked.store(true, Ordering::Release);
            let start = Instant::now();
            while !stop.load(Ordering::Acquire) {
                assert!(start.elapsed() < LIMIT);
                thread::sleep(Duration::from_millis(5));
            }
            Ok(Acquisition {
                canceled: true,
                ..Default::default()
            })
        },
    )
    .unwrap();
    assert!(report.canceled && report.issue.is_none());
}

#[test]
fn busy_queries_pre_canceled_jobs_and_setup_errors_keep_their_own_result() {
    assert!(matches!(
        super::ensure_pending(Some(Instant::now())),
        Err(ScannerError::Interrupted)
    ));
    let gate = Mutex::new(());
    let _first = exclusive(&gate).unwrap();
    assert!(matches!(exclusive(&gate), Err(ScannerError::Busy)));
    let report = transfer(
        &AtomicBool::new(true),
        ScanPreview::new(|_| {}),
        Duration::ZERO,
        GRACE,
        |_, _| panic!("Canceled before the driver started"),
    )
    .unwrap();
    assert!(report.canceled);
    assert!(matches!(
        transfer(
            &AtomicBool::new(false),
            ScanPreview::new(|_| {}),
            Duration::ZERO,
            GRACE,
            |_, _| Err(ScannerError::SourceMissing)
        ),
        Err(ScannerError::SourceMissing)
    ));
    assert_eq!(DriverTimeouts::current(), DriverTimeouts::default());
}

#[test]
fn the_page_that_crosses_the_limit_stops_the_local_driver_before_its_next_request() {
    let ceiling = crate::ScanLimits {
        sides: 1.try_into().unwrap(),
        ..Default::default()
    };
    let (observed, received) = mpsc::channel();
    let mut preview = ScanPreview::new(|_| {})
        .with_limits(ceiling)
        .on_page(move |page| observed.send(page.name().to_owned()).unwrap());
    preview.begin_transfer();
    let cancel = AtomicBool::new(false);
    let report = transfer(&cancel, preview, LIMIT, LIMIT, |stop, events| {
        let mut batch = ImportBatch::default();
        events.accept(&mut batch, page("Front"))?;
        assert!(!stop.load(Ordering::Acquire));
        events.accept(&mut batch, page("Back"))?;
        assert!(stop.load(Ordering::Acquire));
        // Some drivers report a final pending side even after acknowledging a stop.
        events.accept(&mut batch, page("Late"))?;
        Ok(Acquisition {
            canceled: true,
            ..Default::default()
        })
    })
    .unwrap();
    assert_eq!(received.try_iter().collect::<Vec<_>>(), ["Front"]);
    assert!(!cancel.load(Ordering::Acquire) && !report.canceled);
    assert_eq!(report.batch.pages.len(), 1);
    assert_eq!(
        report.issue.unwrap().scan_limit(),
        Some(crate::ScanLimitExceeded::Sides(ceiling.sides))
    );
}

#[test]
fn a_driver_observes_completed_usage_without_reserving_the_same_page_twice() {
    let limits = crate::ScanLimits {
        sides: 2.try_into().unwrap(),
        mebibytes: 1.try_into().unwrap(),
    };
    let mut preview = ScanPreview::new(|_| {}).with_limits(limits);
    preview.begin_transfer();
    let report = transfer(
        &AtomicBool::new(false),
        preview,
        LIMIT,
        LIMIT,
        move |_, events| {
            let mut batch = ImportBatch::default();
            events.check_decoded(limits.bytes())?;
            let front = page("Front");
            let remaining = limits.bytes() - front.decoded_bytes();
            events.accept(&mut batch, front)?;
            events.check_decoded(remaining)?;
            assert_eq!(
                events
                    .check_decoded(remaining + 1)
                    .unwrap_err()
                    .scan_limit(),
                Some(crate::ScanLimitExceeded::Decoded(limits.mebibytes))
            );
            events.accept(&mut batch, page("Back"))?;
            let error = events.check_decoded(1).unwrap_err();
            Ok(Acquisition {
                batch,
                issue: Some(error),
                canceled: false,
            })
        },
    )
    .unwrap();
    assert_eq!(report.batch.pages.len(), 2);
    assert_eq!(
        report.issue.unwrap().scan_limit(),
        Some(crate::ScanLimitExceeded::Sides(limits.sides))
    );
}
