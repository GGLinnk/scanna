//! Keep the lifetime of a driver call separate from its result and any retained callbacks.

use super::ScannerError;
use std::sync::{
    Arc, Mutex, Weak,
    mpsc::{self, Receiver, SyncSender},
};

static BLOCKED: Mutex<Vec<Weak<()>>> = Mutex::new(Vec::new());

fn blocked() -> std::sync::MutexGuard<'static, Vec<Weak<()>>> {
    let mut calls = BLOCKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    calls.retain(|call| call.strong_count() > 0);
    calls
}

/// Returns the number of local driver threads still running after a waiting limit expired.
///
/// This process keeps the driver and its device reservation alive until the call returns.
/// Avoid waiting for these threads at shutdown. A count of zero does not establish that
/// a scanner is available. Active scans within their deadline, isolated SANE processes,
/// AirScan requests and Image Capture sessions do not contribute to this count.
pub fn stuck_driver_threads() -> usize {
    blocked().len()
}

pub(super) struct Call<T> {
    pub(super) messages: Receiver<T>,
    live: Weak<()>,
}

impl<T: Send + 'static> Call<T> {
    pub(super) fn start(
        run: impl FnOnce(Weak<SyncSender<T>>) -> T + Send + 'static,
    ) -> Result<Self, ScannerError> {
        let (sender, messages) = mpsc::sync_channel(0);
        let token = Arc::new(());
        let live = Arc::downgrade(&token);
        std::thread::Builder::new()
            .name("scanna-local-driver".into())
            .spawn(move || {
                let sender = Arc::new(sender);
                let result = run(Arc::downgrade(&sender));
                // A driver retaining a callback cannot retain the liveness token.
                drop(token);
                let _ = sender.send(result);
            })
            .map_err(ScannerError::Start)?;
        Ok(Self { messages, live })
    }

    pub(super) fn expired(&self, action: &'static str) -> ScannerError {
        blocked().push(self.live.clone());
        ScannerError::DriverBlocked { action }
    }
}
