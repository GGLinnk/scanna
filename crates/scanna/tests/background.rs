//! Synchronize callbacks explicitly so a fast sample scanner cannot hide a missed wakeup.

use scanna::{
    ScanHandle, ScanPreview, ScanProfile, ScanRequest, ScanWaitError, Scanner, ScannerError,
    scanner,
};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(10);

fn request() -> ScanRequest {
    let device = Scanner::sample();
    let source = scanner::sources(&device).unwrap().remove(2);
    source.request(&device, source.defaults(), false).unwrap()
}

#[test]
fn dropping_every_handle_keeps_the_rest_of_the_duplex_job_and_one_completion() {
    let (page_tx, page_rx) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let preview = ScanPreview::new(|_| {}).on_page(move |page| {
        page_tx.send(page.clone()).unwrap();
        if page.name() == "Sheet 1 · Front" {
            gate.lock().unwrap().recv_timeout(LIMIT).unwrap();
        }
    });
    let (tx, rx) = mpsc::channel();
    let handle =
        ScanHandle::start(request(), preview, move |result| tx.send(result).unwrap()).unwrap();
    let first = page_rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(handle.received(), 1);
    let other = handle.clone();
    drop(handle);
    drop(other);
    release.send(()).unwrap();
    let report = rx.recv_timeout(LIMIT).unwrap().unwrap();
    assert!(!report.canceled && report.issue.is_none());
    assert_eq!(report.batch.pages.len(), 4);
    assert!(report.batch.pages[0].same_view(&first));
    for page in &report.batch.pages[1..] {
        assert!(page.same_view(&page_rx.recv_timeout(LIMIT).unwrap()));
    }
    assert!(page_rx.try_recv().is_err() && rx.try_recv().is_err());
}

#[test]
fn completion_includes_the_callback_and_wakes_every_waiter() {
    let (tx, rx) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (handle_tx, handle_rx) = mpsc::channel::<ScanHandle>();
    let profile = ScanProfile {
        request: Some(request()),
        ..Default::default()
    };
    let handle = ScanHandle::start_profile(profile, ScanPreview::new(|_| {}), move |result| {
        let handle = handle_rx.recv_timeout(LIMIT).unwrap();
        assert_eq!(handle.wait(), Err(ScanWaitError::Callback));
        assert_eq!(handle.wait_timeout(Duration::ZERO), Ok(false));
        tx.send(result.unwrap().batch.pages.len()).unwrap();
        gate.recv_timeout(LIMIT).unwrap();
    })
    .unwrap();
    handle_tx.send(handle.clone()).unwrap();
    assert_eq!(rx.recv_timeout(LIMIT).unwrap(), 4);
    assert_eq!(handle.received(), 4);
    assert!(!handle.is_done());
    assert!(!handle.wait_timeout(Duration::from_millis(5)).unwrap());
    assert!(!handle.cancellation_requested());
    let waiters: Vec<_> = (0..4)
        .map(|_| {
            let copy = handle.clone();
            std::thread::spawn(move || copy.wait_timeout(LIMIT))
        })
        .collect();
    release.send(()).unwrap();
    for waiter in waiters {
        assert!(waiter.join().unwrap().unwrap());
    }
    assert!(handle.is_done());
    handle.wait().unwrap();
    assert!(handle.wait_timeout(Duration::ZERO).unwrap());
}

#[test]
fn a_page_callback_can_cancel_from_a_clone_but_cannot_wait_for_itself() {
    let (tx, rx) = mpsc::channel::<ScanHandle>();
    let rx = Mutex::new(rx);
    let preview = ScanPreview::new(|_| {}).on_page(move |_| {
        let handle = rx.lock().unwrap().recv_timeout(LIMIT).unwrap();
        assert_eq!(handle.wait_timeout(LIMIT), Err(ScanWaitError::Callback));
        assert_eq!(handle.received(), 1);
        handle.cancel();
    });
    let (send, receive) = mpsc::channel();
    let handle =
        ScanHandle::start(request(), preview, move |result| send.send(result).unwrap()).unwrap();
    tx.send(handle.clone()).unwrap();
    assert!(handle.wait_timeout(LIMIT).unwrap());
    let report = receive.try_recv().unwrap().unwrap();
    assert!(handle.cancellation_requested() && report.canceled);
    assert_eq!(report.batch.pages.len(), 1);
    assert_eq!(report.batch.pages[0].name(), "Sheet 1 · Front");
}

#[test]
fn an_invalid_request_delivers_one_error_and_no_pages() {
    let mut invalid = request();
    invalid.page_limit = Some(3);
    let (tx, rx) = mpsc::channel();
    let handle = ScanHandle::start(invalid, ScanPreview::new(|_| {}), move |result| {
        tx.send(result).unwrap()
    })
    .unwrap();
    assert!(handle.wait_timeout(LIMIT).unwrap());
    assert_eq!(handle.received(), 0);
    assert!(matches!(rx.try_recv(), Ok(Err(ScannerError::PageLimit))));
    assert!(rx.try_recv().is_err());
}

#[cfg(panic = "unwind")]
#[test]
fn an_interrupted_observer_retains_confirmed_pages_and_never_promotes_a_preview() {
    for preview_only in [false, true] {
        let mut job = request();
        if preview_only {
            let device = Scanner::sample();
            let bed = scanner::sources(&device).unwrap().remove(0);
            job = bed.request(&device, bed.defaults(), true).unwrap();
        }
        let preview = ScanPreview::new(|_| {}).on_page(|_| panic!("Simulated observer failure"));
        let (tx, rx) = mpsc::channel();
        let handle =
            ScanHandle::start(job, preview, move |result| tx.send(result).unwrap()).unwrap();
        assert!(handle.wait_timeout(LIMIT).unwrap());
        if preview_only {
            assert_eq!(handle.received(), 0);
            assert!(matches!(rx.try_recv(), Ok(Err(ScannerError::Interrupted))));
        } else {
            let report = rx.try_recv().unwrap().unwrap();
            assert!(matches!(report.issue, Some(ScannerError::Interrupted)));
            assert_eq!(report.batch.pages.len(), 1);
            assert_eq!(handle.received(), 1);
        }
    }
}

#[cfg(panic = "unwind")]
#[test]
fn an_unwinding_final_callback_releases_the_waiters() {
    let mut invalid = request();
    invalid.page_limit = Some(3);
    let (tx, rx) = mpsc::channel();
    let handle = ScanHandle::start(invalid, ScanPreview::new(|_| {}), move |_| {
        tx.send(()).unwrap();
        panic!("Simulated final callback failure");
    })
    .unwrap();
    assert!(handle.wait_timeout(LIMIT).unwrap());
    rx.try_recv().unwrap();
    assert!(handle.is_done());
}

#[test]
fn dropping_a_polling_owner_still_cancels_the_scan_even_with_a_shared_observer() {
    let (page, arrived) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let events = ScanPreview::new(|_| {}).on_page(move |_| {
        page.send(()).unwrap();
        gate.lock().unwrap().recv_timeout(LIMIT).unwrap();
    });
    let task = scanna::ScanTask::start(request(), events).unwrap();
    let observer = task.handle().clone();
    arrived.recv_timeout(LIMIT).unwrap();
    drop(task);
    assert!(observer.cancellation_requested());
    release.send(()).unwrap();
    assert!(observer.wait_timeout(LIMIT).unwrap());
    assert_eq!(observer.received(), 1);
    assert!(arrived.try_recv().is_err());
}
