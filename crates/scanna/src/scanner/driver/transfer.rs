//! Forward each complete page on the acquisition thread. The driver owns no user callbacks.

use super::{
    Call, ScannerError,
    defaults::{POLL, STOP_GRACE},
};
use crate::{Acquisition, Page, ScanPreview, scanner::ScanFrame};
use std::{
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender, SyncSender},
    },
    time::{Duration, Instant},
};

type Report = Result<Acquisition, ScannerError>;

enum Event {
    Frame(ScanFrame, Sender<()>),
    Page(Box<Page>, Sender<()>),
    Finished(Box<Report>),
}

fn send(output: &Weak<SyncSender<Event>>, message: impl FnOnce(Sender<()>) -> Event) {
    if let Some(output) = output.upgrade() {
        let (finished, wait) = mpsc::channel();
        if output.send(message(finished)).is_ok() {
            // The receiver drops its receipt after the observer or streaming consumer returns.
            let _ = wait.recv();
        }
    }
}

struct Transfer {
    call: Call<Event>,
    stop: Arc<AtomicBool>,
    progress: Arc<AtomicBool>,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        // Also release the driver after a direct observer unwinds.
        self.stop.store(true, Ordering::Release);
    }
}

pub(in crate::scanner) fn acquire(
    reservation: crate::scanner::acquisition::Reservation,
    cancel: &AtomicBool,
    preview: ScanPreview,
    run: impl FnOnce(Arc<AtomicBool>, ScanPreview) -> Report + Send + 'static,
) -> Report {
    transfer(
        cancel,
        preview,
        super::DriverTimeouts::current().idle,
        STOP_GRACE,
        move |signal, events| {
            let _reservation = reservation;
            run(signal, events)
        },
    )
}

pub(super) fn transfer(
    cancel: &AtomicBool,
    mut preview: ScanPreview,
    idle: Duration,
    grace: Duration,
    run: impl FnOnce(Arc<AtomicBool>, ScanPreview) -> Report + Send + 'static,
) -> Report {
    if cancel.load(Ordering::Acquire) {
        return Ok(Acquisition {
            canceled: true,
            ..Default::default()
        });
    }

    let stop = Arc::<AtomicBool>::default();
    let progress = Arc::<AtomicBool>::default();
    let signal = stop.clone();
    let input = progress.clone();
    // Assign the physical side and orientation exactly once, at the driver boundary.
    let duplex = preview.duplex_back.take();
    let tracking = preview.tracking.as_ref().map(|meter| meter.relay());
    let call = Call::start(move |output| {
        if signal.load(Ordering::Acquire) {
            return Event::Finished(Box::new(Ok(Acquisition {
                canceled: true,
                ..Default::default()
            })));
        }
        let frames = output.clone();
        let mut events = ScanPreview::new(move |frame| {
            send(&frames, |receipt| Event::Frame(frame, receipt));
        })
        .on_input(move || input.store(true, Ordering::Release))
        .into_pages(Arc::default(), move |page| {
            send(&output, |receipt| Event::Page(Box::new(page), receipt));
        });
        events.duplex_back = duplex;
        events.tracking = tracking;
        Event::Finished(Box::new(run(signal, events)))
    })?;
    Transfer {
        call,
        stop,
        progress,
    }
    .receive(&preview, cancel, idle, grace)
}

impl Transfer {
    fn receive(
        &self,
        preview: &ScanPreview,
        cancel: &AtomicBool,
        idle: Duration,
        grace: Duration,
    ) -> Report {
        let mut report = Acquisition::default();
        let mut progress = Instant::now();
        let mut stopping = None;
        let mut timed_out = false;
        loop {
            if self.progress.swap(false, Ordering::Acquire) {
                progress = Instant::now();
            }
            if let Some(start) = stopping {
                if Instant::now().duration_since(start) >= grace {
                    let blocked = self.call.expired("stop the scan");
                    report.issue.get_or_insert(blocked);
                    report.canceled = cancel.load(Ordering::Acquire);
                    return Ok(report);
                }
            } else {
                let canceled = cancel.load(Ordering::Acquire);
                timed_out = !canceled && !idle.is_zero() && progress.elapsed() >= idle;
                if canceled || timed_out {
                    self.stop.store(true, Ordering::Release);
                    stopping = Some(Instant::now());
                }
            }
            let result = match self.call.messages.recv_timeout(POLL) {
                Ok(Event::Frame(frame, receipt)) => {
                    if report.issue.is_none() {
                        preview.publish_frame(frame);
                    }
                    self.acknowledge(cancel, receipt);
                    progress = Instant::now();
                    continue;
                }
                Ok(Event::Page(page, receipt)) => {
                    if report.issue.is_none()
                        && let Err(error) = preview.accept(&mut report.batch, *page)
                    {
                        // Signal the driver before releasing its receipt. Preserve the caller's flag.
                        report.issue = Some(error);
                        self.stop.store(true, Ordering::Release);
                        stopping.get_or_insert_with(Instant::now);
                    }
                    self.acknowledge(cancel, receipt);
                    progress = Instant::now();
                    continue;
                }
                Ok(Event::Finished(result)) => *result,
                Err(RecvTimeoutError::Disconnected) => Err(ScannerError::Interrupted),
                Err(RecvTimeoutError::Timeout) => continue,
            };
            report.canceled = cancel.load(Ordering::Acquire);
            match result {
                Ok(done) => {
                    report.batch.failures = done.batch.failures;
                    if report.issue.is_none() {
                        for page in done.batch.pages {
                            if let Err(error) = preview.accept(&mut report.batch, page) {
                                report.issue = Some(error);
                                return Ok(report);
                            }
                        }
                        report.issue = done.issue;
                        report.canceled |= done.canceled && !timed_out;
                    }
                }
                Err(_) if report.issue.is_some() => return Ok(report),
                Err(error) if !timed_out && preview.received(&report.batch) == 0 => {
                    return Err(error);
                }
                Err(error) => report.issue = Some(error),
            }
            if timed_out && report.issue.is_none() {
                report.issue = Some(ScannerError::DriverIdle);
            }
            return Ok(report);
        }
    }

    fn acknowledge(&self, cancel: &AtomicBool, receipt: Sender<()>) {
        if cancel.load(Ordering::Acquire) {
            self.stop.store(true, Ordering::Release);
        }
        drop(receipt);
    }
}
