use std::{sync::OnceLock, time::Duration};

use super::ScannerError;

static TIMEOUTS: OnceLock<DriverTimeouts> = OnceLock::new();

/// Waiting limits for local WIA and SANE drivers.
///
/// A zero duration disables the corresponding deadline. Explicit cancellation
/// still bounds the wait for an in-process transfer to release the device.
/// [crate::SaneWorker::enable_with_queries] uses the query limit for each private lookup.
/// AirScan, Image Capture and private SANE transfers manage their own deadlines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriverTimeouts {
    /// Time allowed for device discovery, reading sources or listing maintenance actions.
    pub query: Duration,
    /// Maximum inactivity during direct acquisition or a requested maintenance operation.
    pub idle: Duration,
}

impl DriverTimeouts {
    /// Maximum default length of a local discovery or source query, in seconds.
    pub const DEFAULT_QUERY_SECONDS: u64 = 30;

    /// Default time without scan progress, in seconds.
    pub const DEFAULT_IDLE_SECONDS: u64 = 300;

    /// Returns the configured limits or the defaults before configuration.
    pub fn current() -> Self {
        TIMEOUTS.get().copied().unwrap_or_default()
    }

    /// Sets the limits once at startup, before calling the local drivers.
    ///
    /// # Errors
    ///
    /// Returns [ScannerError::Busy] if the application has already set the limits.
    pub fn install(self) -> Result<(), ScannerError> {
        TIMEOUTS.set(self).map_err(|_| ScannerError::Busy)
    }
}

impl Default for DriverTimeouts {
    fn default() -> Self {
        Self {
            query: Duration::from_secs(Self::DEFAULT_QUERY_SECONDS),
            idle: Duration::from_secs(Self::DEFAULT_IDLE_SECONDS),
        }
    }
}
