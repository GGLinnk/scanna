//! Count physical sides before cleanup or splitting, independently of saved file sizes.

mod exceeded;
mod page;
mod page_exceeded;
mod tracking;
mod usage;
pub(in crate::scanner) use tracking::Tracking;

pub use exceeded::ScanLimitExceeded;
pub use page::PageLimits;
pub use page_exceeded::PageLimitExceeded;
use std::{num::NonZeroU32, sync::RwLock};
pub(in crate::scanner) use usage::Usage;

static ACTIVE: RwLock<ScanLimits> = RwLock::new(ScanLimits::DEFAULT);

/// Resource limits for one transfer on any scanner source.
///
/// The scanner checks each available header against the remaining allowance before
/// expanding the full image. When the driver supplies an unknown height, each
/// additional row must fit. Local file sources must fit before a physical crop.
/// Each completed side counts once at its decoded channel count and sample depth.
/// The count starts over for each acquisition, including the next job in a series.
/// A requested feeder count is a separate instruction to stop successfully.
/// These limits do not bound an entire document, temporary decoding or process memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScanLimits {
    /// Maximum number of completed physical sides, including blanks.
    pub sides: NonZeroU32,
    /// Maximum decoded size in MiB for sides retained together.
    pub mebibytes: NonZeroU32,
}

impl ScanLimits {
    /// Returns the process defaults for the next acquisition.
    pub fn current() -> Self {
        *ACTIVE
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Sets the limits for subsequent transfers without changing active jobs.
    ///
    /// Use [crate::ScanPreview::with_limits] for an independent per-job override.
    pub fn apply(self) {
        *ACTIVE
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = self;
    }

    /// Returns the maximum decoded size in bytes.
    pub fn bytes(self) -> u64 {
        u64::from(self.mebibytes.get()) * crate::scanner::defaults::MEBIBYTE
    }
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}
