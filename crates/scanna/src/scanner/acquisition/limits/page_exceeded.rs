//! Preserve the original page limit when the application changes its settings.

use crate::ScannerError;
use std::{io, num::NonZeroU64};

/// The page limit that stopped input before the side could be accepted.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize,
)]
pub enum PageLimitExceeded {
    /// The scanner stream exceeded its byte allowance.
    #[error(
        "Page input exceeds {0} bytes. Check the last sheet and lower the resolution or raise the input limit"
    )]
    Input(NonZeroU64),
    /// The decoded page exceeded its permitted area.
    #[error(
        "Page exceeds {0} pixels. Check the last sheet and lower the resolution or raise the pixel limit"
    )]
    Pixels(NonZeroU64),
}

impl From<PageLimitExceeded> for ScannerError {
    fn from(limit: PageLimitExceeded) -> Self {
        Self::Start(io::Error::new(io::ErrorKind::InvalidData, limit))
    }
}

impl ScannerError {
    /// Returns the input or pixel ceiling that prevented accepting one side.
    ///
    /// A feeder count, aggregate scan limit or driver-specific limit returns `None`.
    pub fn page_size_limit(&self) -> Option<PageLimitExceeded> {
        let Self::Start(error) = self else {
            return None;
        };
        error
            .get_ref()?
            .downcast_ref::<PageLimitExceeded>()
            .copied()
    }
}
