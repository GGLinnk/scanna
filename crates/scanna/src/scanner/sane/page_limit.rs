//! Bound a single physical side independently of the feeder count.

use crate::scanner::defaults::MEBIBYTE;
use std::{num::NonZeroU32, sync::RwLock};

static ACTIVE: RwLock<SanePageLimit> = RwLock::new(SanePageLimit::DEFAULT);

/// Size limit shared by direct SANE transfers and the isolated [crate::SaneWorker].
///
/// The limit applies separately to padded input and to decoded samples across all channels.
/// Both buffers may coexist during decoding.
/// This does not bound the memory used by a whole application or document.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SanePageLimit {
    /// Maximum size of either representation of one side in mebibytes.
    pub mebibytes: NonZeroU32,
}

impl SanePageLimit {
    /// Returns the setting for the next local SANE transfer.
    pub fn current() -> Self {
        *ACTIVE
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Changes the process setting without affecting transfers already reading a page or batch.
    pub fn apply(self) {
        *ACTIVE
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = self;
    }

    /// Returns the maximum byte count for either representation of one side.
    pub fn bytes(self) -> u64 {
        u64::from(self.mebibytes.get()) * MEBIBYTE
    }

    /// Checks the input or decoded size of one side before allocating its buffer.
    ///
    /// Call separately for the padded input and the complete unpacked image.
    ///
    /// # Errors
    ///
    /// Sizes above the limit return a [crate::ScannerError] with [crate::ScannerError::sane_page_limit].
    pub fn check_bytes(self, bytes: u64) -> Result<(), crate::ScannerError> {
        if bytes > self.bytes() {
            return Err(self.exceeded());
        }
        Ok(())
    }
}
