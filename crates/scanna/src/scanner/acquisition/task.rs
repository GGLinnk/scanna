//! Poll one pending acquisition and cancel it when the owner goes away.

use super::{Acquisition, ScanHandle, ScanPreview, ScanRequest, ScannerError};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// A cancellable background scan with non-blocking result delivery.
///
/// Poll from a running event loop, including the main event loop on macOS.
/// Dropping the owner requests cancellation without blocking the caller.
/// Use [ScanHandle::start] for a scan that should continue without its owner.
pub struct ScanTask {
    handle: ScanHandle,
    result: Option<Receiver<Result<Acquisition, ScannerError>>>,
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
        let handle = ScanHandle::start(request, preview, move |report| {
            let _ = sender.send(report);
        })?;
        Ok(Self {
            handle,
            result: Some(result),
        })
    }

    /// Shares progress and cancellation while the task retains ownership of its result.
    ///
    /// A clone of this handle does not prevent cancellation when the task drops.
    pub fn handle(&self) -> &ScanHandle {
        &self.handle
    }

    /// Requests cancellation and lets the driver return already completed pages.
    pub fn cancel(&self) {
        self.handle.cancel();
    }

    /// Takes the final result once and returns no value while the driver is still running.
    ///
    /// If the thread exits without a result, completed pages remain available with
    /// [ScannerError::Interrupted] in [Acquisition::issue].
    pub fn poll(&mut self) -> Option<Result<Acquisition, ScannerError>> {
        let report = match self.result.as_ref()?.try_recv() {
            Ok(report) => report,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(ScannerError::Interrupted),
        };
        self.result = None;
        Some(report)
    }

    /// Indicates whether the caller already received the final result.
    pub fn finished(&self) -> bool {
        self.result.is_none()
    }
}

impl Drop for ScanTask {
    fn drop(&mut self) {
        if !self.finished() {
            self.cancel();
        }
    }
}
