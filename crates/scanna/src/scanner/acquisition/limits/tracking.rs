//! Share accepted usage with a driver without giving it any consumer callbacks.

use super::{PageLimits, ScanLimitExceeded, ScanLimits, Usage};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone)]
pub(in crate::scanner) struct Tracking {
    usage: Arc<Mutex<Usage>>,
    relay: bool,
}

impl Tracking {
    pub(in crate::scanner) fn new(limits: ScanLimits, page: PageLimits, collect: bool) -> Self {
        Self {
            usage: Arc::new(Mutex::new(Usage::new(limits, page, collect))),
            relay: false,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Usage> {
        self.usage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(in crate::scanner) fn relay(&self) -> Self {
        Self {
            usage: self.usage.clone(),
            relay: true,
        }
    }

    pub(in crate::scanner) fn snapshot(&self) -> Usage {
        *self.lock()
    }

    pub(in crate::scanner) fn record(&self, bytes: u64) -> Result<(), ScanLimitExceeded> {
        // The relay waits for the receiver's acknowledgement before the next page.
        if !self.relay {
            self.lock().admit(bytes)?;
        }
        Ok(())
    }
}
