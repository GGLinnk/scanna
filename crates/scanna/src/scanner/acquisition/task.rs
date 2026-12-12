//! Non-blocking scanner jobs and process-local device reservation.

use super::{Acquisition, ScanPreview, ScanRequest, ScannerError};
use std::{
    collections::HashSet,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
};

static DEVICES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Holds a device reservation until the driver has returned, including after cancellation.
pub(in crate::scanner) struct Reservation(String);

impl Reservation {
    pub(in crate::scanner) fn claim(id: &str) -> Result<Self, ScannerError> {
        let mut active = DEVICES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !active.insert(id.to_owned()) {
            return Err(ScannerError::Busy);
        }
        Ok(Self(id.to_owned()))
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        DEVICES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.0);
    }
}

/// A cancellable background scan with non-blocking result delivery.
///
/// Poll from a running event loop, including the main event loop on macOS.
/// Dropping the handle requests cancellation without blocking the caller.
pub struct ScanTask {
    cancel: Arc<AtomicBool>,
    result: Receiver<Result<Acquisition, ScannerError>>,
    pending: Option<Receiver<crate::Page>>,
}

impl ScanTask {
    /// Starts a driver transfer and forwards live frames and completed pages to the preview consumer.
    ///
    /// # Errors
    ///
    /// A thread creation error is returned immediately.
    /// Device and transfer errors arrive through [Self::poll].
    pub fn start(request: ScanRequest, preview: ScanPreview) -> Result<Self, ScannerError> {
        let (sender, result) = mpsc::sync_channel(1);
        let cancel = Arc::<AtomicBool>::default();
        let signal = cancel.clone();
        let (snapshots, pending) = mpsc::channel();
        let preview = if request.preview {
            preview
        } else {
            preview.observe(move |page| {
                let _ = snapshots.send(page.clone());
            })
        };
        std::thread::Builder::new()
            .name("scanna-acquisition".into())
            .spawn(move || {
                let _ = sender.send(crate::scanner::acquire(request, signal, preview));
            })
            .map_err(ScannerError::Start)?;
        Ok(Self {
            cancel,
            result,
            pending: Some(pending),
        })
    }

    /// Requests cancellation and lets the driver return already completed pages.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Takes the final result once and returns no value while the driver is still running.
    ///
    /// If the thread exits without a result, completed pages remain available with
    /// [`ScannerError::Interrupted`] in [`Acquisition::issue`].
    pub fn poll(&mut self) -> Option<Result<Acquisition, ScannerError>> {
        let pending = self.pending.as_ref()?;
        let result = match self.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Acquisition::interrupted(
                pending.try_iter().collect(),
                self.cancel.load(Ordering::Relaxed),
            ),
        };
        self.pending = None;
        Some(result)
    }

    /// Indicates whether the caller already received the final result.
    pub fn finished(&self) -> bool {
        self.pending.is_none()
    }
}

impl Drop for ScanTask {
    fn drop(&mut self) {
        if !self.finished() {
            self.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reservation_is_per_device_and_released_after_the_worker_returns() {
        let guard = Reservation::claim("scanner A").unwrap();
        assert!(matches!(
            Reservation::claim("scanner A"),
            Err(ScannerError::Busy)
        ));
        assert!(Reservation::claim("scanner B").is_ok());
        drop(guard);
        assert!(Reservation::claim("scanner A").is_ok());
    }
}
