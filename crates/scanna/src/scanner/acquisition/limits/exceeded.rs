//! Identify the limit that stopped a transfer even after a session setting changes.

use crate::ScannerError;
use std::{io, num::NonZeroU32};

/// The reason a decoded side could not join the current acquisition.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize,
)]
pub enum ScanLimitExceeded {
    /// The transfer would contain more physical sides than allowed.
    #[error(
        "Scan side limit reached ({0}). Check the last sheet and split the stack or raise the side limit"
    )]
    Sides(NonZeroU32),
    /// The transfer would retain more decoded bytes than allowed.
    #[error(
        "Scan exceeds {0} MiB of decoded images. Check the last sheet and reduce the resolution or raise the scan size limit"
    )]
    Decoded(NonZeroU32),
}

impl From<ScanLimitExceeded> for ScannerError {
    fn from(limit: ScanLimitExceeded) -> Self {
        Self::Start(io::Error::new(io::ErrorKind::InvalidData, limit))
    }
}

impl ScannerError {
    /// Returns the acquisition limit that stopped this transfer.
    ///
    /// A feeder count, per-side SANE failure or user cancellation returns `None`.
    pub fn scan_limit(&self) -> Option<ScanLimitExceeded> {
        let Self::Start(error) = self else {
            return None;
        };
        error
            .get_ref()?
            .downcast_ref::<ScanLimitExceeded>()
            .copied()
    }
}
