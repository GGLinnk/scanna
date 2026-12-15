//! Share cancellation and completion while keeping the result on a single delivery path.

use super::{Acquisition, DuplexBack, ScanPreview, ScanRequest, ScannerError};
use crate::{ScanProfile, ScanWaitError};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

type Report = Result<Acquisition, ScannerError>;

thread_local! {
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

#[derive(Debug, Default)]
struct Completion {
    done: Mutex<bool>,
    ready: Condvar,
    received: Arc<AtomicUsize>,
    interrupted: AtomicBool,
}

// Release all waiters even if the client's final callback unwinds.
struct Finishing(Arc<Completion>);

impl Drop for Finishing {
    fn drop(&mut self) {
        *self.0.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.ready.notify_all();
    }
}

/// A shared background scan with one final callback.
///
/// Clones control the same transfer.
/// Dropping every copy lets the driver finish while the process remains open.
/// For a result that an event loop can poll and cancel on drop, use [crate::ScanTask].
/// On macOS keep the main event loop running so Image Capture can make progress.
///
/// # Examples
///
/// ```
/// use scanna::{ScanHandle, ScanPreview, Scanner, scanner};
/// use std::sync::mpsc;
///
/// let scanner = Scanner::sample();
/// let bed = scanner::sources(&scanner)?.remove(0);
/// let request = bed.request(&scanner, bed.defaults(), false).unwrap();
/// let (send, receive) = mpsc::channel();
/// let handle = ScanHandle::start(request, ScanPreview::new(|_| {}), move |report| {
///     let _ = send.send(report);
/// })?;
/// let scan = receive.recv()??;
/// assert_eq!(scan.batch.pages.len(), 1);
/// assert_eq!(handle.received(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct ScanHandle {
    cancel: Arc<AtomicBool>,
    completion: Arc<Completion>,
}

impl ScanHandle {
    /// Starts one transfer and calls `finish` once on the worker thread.
    ///
    /// Inspect [Acquisition::issue] for failures after a completed page.
    /// If an observer unwinds, confirmed captures survive with [ScannerError::Interrupted].
    /// A bed preview never counts as a completed capture.
    ///
    /// # Errors
    ///
    /// Returns [ScannerError::Start] if the worker cannot start.
    /// All later results, including invalid requests, go to `finish`.
    pub fn start(
        request: ScanRequest,
        preview: ScanPreview,
        finish: impl FnOnce(Result<Acquisition, ScannerError>) + Send + 'static,
    ) -> Result<Self, ScannerError> {
        Self::launch(
            !request.preview,
            preview,
            move |stop, events| crate::scanner::acquire(request, stop, events),
            finish,
        )
    }

    /// Starts a profile transfer with the same callbacks as [Self::start].
    ///
    /// [ScanProfile::acquire] overlaps eligible feeder transfers with recognition.
    /// Apply [ScanProfile::process] to the completed physical pages before export.
    ///
    /// # Errors
    ///
    /// Returns [ScannerError::Start] if no worker could be created.
    /// An incomplete profile or driver failure reaches the final callback.
    pub fn start_profile(
        profile: ScanProfile,
        preview: ScanPreview,
        finish: impl FnOnce(Result<Acquisition, ScannerError>) + Send + 'static,
    ) -> Result<Self, ScannerError> {
        Self::start_profile_with_back_side(profile, DuplexBack::default(), preview, finish)
    }

    /// Starts [ScanProfile::acquire_with_back_side] on a transfer thread.
    ///
    /// Completed page callbacks and recovery snapshots contain the corrected backs.
    /// The original profile remains reusable with either orientation.
    ///
    /// # Errors
    ///
    /// Returns [ScannerError::Start] if the worker cannot start.
    /// Request and device errors reach the final callback.
    pub fn start_profile_with_back_side(
        profile: ScanProfile,
        back: DuplexBack,
        preview: ScanPreview,
        finish: impl FnOnce(Result<Acquisition, ScannerError>) + Send + 'static,
    ) -> Result<Self, ScannerError> {
        Self::launch(
            profile
                .request
                .as_ref()
                .is_some_and(|request| !request.preview),
            preview,
            move |stop, events| profile.acquire_with_back_side(back, stop, events),
            finish,
        )
    }

    pub(super) fn controller(cancel: Arc<AtomicBool>) -> Self {
        Self {
            cancel,
            completion: Arc::default(),
        }
    }

    pub(super) fn interrupted(&self) -> bool {
        self.completion.interrupted.load(Ordering::Acquire)
    }

    fn launch(
        capture: bool,
        preview: ScanPreview,
        transfer: impl FnOnce(Arc<AtomicBool>, ScanPreview) -> Report + Send + 'static,
        finish: impl FnOnce(Report) + Send + 'static,
    ) -> Result<Self, ScannerError> {
        let handle = Self::controller(Arc::default());
        let worker = handle.clone();
        std::thread::Builder::new()
            .name("scanna-acquisition".into())
            .spawn(move || {
                let _finished = Finishing(Arc::clone(&worker.completion));
                let (send, snapshots) = mpsc::channel();
                let events = preview.guarded(worker.clone());
                let events = if capture {
                    let received = Arc::clone(&worker.completion.received);
                    events
                        .count_streamed_pages()
                        .into_pages(received, move |page| {
                            let _ = send.send(page);
                        })
                } else {
                    events
                };
                // Only immutable page snapshots cross the unwind boundary.
                let result = catch_unwind(AssertUnwindSafe(|| {
                    transfer(Arc::clone(&worker.cancel), events)
                }));
                let pages: Vec<_> = snapshots.try_iter().collect();
                let report = match result {
                    Ok(Ok(mut report)) if !worker.interrupted() => {
                        if capture {
                            report.batch.pages = pages;
                        }
                        Ok(report)
                    }
                    Ok(Err(error)) if !worker.interrupted() && pages.is_empty() => Err(error),
                    Ok(Err(error)) if !worker.interrupted() => Ok(Acquisition {
                        batch: crate::ImportBatch {
                            pages,
                            ..Default::default()
                        },
                        issue: Some(error),
                        canceled: worker.cancellation_requested(),
                    }),
                    _ => Acquisition::interrupted(pages, worker.cancellation_requested()),
                };
                drop(snapshots);
                IN_CALLBACK.set(true);
                finish(report);
            })
            .map_err(ScannerError::Start)?;
        Ok(handle)
    }

    // Stop at the Rust boundary before unwinding through any native driver.
    pub(super) fn notify(&self, callback: impl FnOnce()) {
        if !self.interrupted() && !Self::call(callback) {
            self.completion.interrupted.store(true, Ordering::Release);
            self.cancel();
        }
    }

    pub(super) fn call(callback: impl FnOnce()) -> bool {
        let previous = IN_CALLBACK.replace(true);
        let outcome = catch_unwind(AssertUnwindSafe(callback));
        IN_CALLBACK.set(previous);
        outcome.is_ok()
    }

    /// Requests cancellation without waiting for the driver.
    ///
    /// Completed captures remain available in the final report.
    /// A late request cannot change a report already delivered.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Indicates whether any caller or an interrupted observer requested cancellation.
    pub fn cancellation_requested(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Counts physical faces before cleanup and cropping, excluding bed previews.
    pub fn received(&self) -> usize {
        self.completion.received.load(Ordering::Relaxed)
    }

    /// Returns true once the final callback has returned or unwound.
    pub fn is_done(&self) -> bool {
        *self
            .completion
            .done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits on a worker thread until the final callback exits.
    ///
    /// Keep a desktop event loop responsive by using [Self::is_done] or the callback.
    ///
    /// # Errors
    ///
    /// An active job cannot be awaited from a scan callback or the macOS main thread.
    pub fn wait(&self) -> Result<(), ScanWaitError> {
        self.wait_for(None).map(|_| ())
    }

    /// Waits up to `timeout` for the final callback to exit.
    ///
    /// Returns false on timeout and leaves the transfer running.
    /// A zero timeout always performs a nonblocking check.
    ///
    /// # Errors
    ///
    /// A blocking wait from a scan callback or the macOS main thread is refused.
    pub fn wait_timeout(&self, timeout: Duration) -> Result<bool, ScanWaitError> {
        self.wait_for(Some(timeout))
    }

    fn wait_for(&self, timeout: Option<Duration>) -> Result<bool, ScanWaitError> {
        let state = &self.completion;
        let done = state.done.lock().unwrap_or_else(PoisonError::into_inner);
        if *done || timeout == Some(Duration::ZERO) {
            return Ok(*done);
        }
        if IN_CALLBACK.get() {
            return Err(ScanWaitError::Callback);
        }
        #[cfg(target_os = "macos")]
        if objc2::MainThreadMarker::new().is_some() {
            return Err(ScanWaitError::MainThread);
        }
        let done = match timeout {
            Some(limit) => {
                state
                    .ready
                    .wait_timeout_while(done, limit, |value| !*value)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => state
                .ready
                .wait_while(done, |value| !*value)
                .unwrap_or_else(PoisonError::into_inner),
        };
        Ok(*done)
    }
}
