//! Take one snapshot of both limits when an AirScan operation starts.

use std::{num::NonZeroU32, sync::RwLock, time::Duration};

static ACTIVE: RwLock<AirScanTimeouts> = RwLock::new(AirScanTimeouts::DEFAULT);

/// Waiting limits shared by AirScan devices in the current process.
///
/// The first request for a page starts both timers.
/// Both include retries and scanner backoff.
/// Both exclude decoding and consumer time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AirScanTimeouts {
    /// Seconds to wait for response headers, including polling for a ready page.
    pub header_seconds: NonZeroU32,
    /// Total seconds to receive one page response, including all its bytes.
    pub page_seconds: NonZeroU32,
}

impl AirScanTimeouts {
    /// Returns the limits that the next AirScan operation will use.
    pub fn current() -> Self {
        *ACTIVE
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Replaces both limits for future requests without changing any active job.
    pub fn apply(self) {
        *ACTIVE
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = self;
    }

    pub(super) fn headers(self) -> Duration {
        Duration::from_secs(self.header_seconds.get().into())
    }

    pub(super) fn page(self) -> Duration {
        Duration::from_secs(self.page_seconds.get().into())
    }
}

impl Default for AirScanTimeouts {
    fn default() -> Self {
        Self::DEFAULT
    }
}
