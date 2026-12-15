//! Bound the input stream and decoded area of one scanner page.

use super::PageLimitExceeded;
use std::{num::NonZeroU64, sync::RwLock};

static ACTIVE: RwLock<PageLimits> = RwLock::new(PageLimits::DEFAULT);

/// Limits for a single source stream and each image it contains.
///
/// A stream is one file, one AirScan response or one physical side from a driver.
/// Input includes padding and separate planes. A multipage file shares one input
/// allowance. Each image gets its own pixel allowance, regardless of color depth.
/// A local crop happens after these checks. These settings do not affect opening
/// ordinary documents or replace the separate [crate::ScanLimits] checks.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PageLimits {
    /// Maximum bytes supplied by the source for one stream.
    pub bytes: NonZeroU64,
    /// Maximum width times height of one decoded side.
    pub pixels: NonZeroU64,
}

impl PageLimits {
    /// Returns the defaults used by new acquisitions in this process.
    pub fn current() -> Self {
        *ACTIVE
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Sets both limits for subsequent acquisitions without changing a running transfer.
    ///
    /// Use [crate::ScanPreview::with_page_limits] for an individual request.
    pub fn apply(self) {
        *ACTIVE
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = self;
    }

    pub(in crate::scanner) fn check_input(self, bytes: u64) -> Result<(), PageLimitExceeded> {
        if bytes > self.bytes.get() {
            return Err(PageLimitExceeded::Input(self.bytes));
        }
        Ok(())
    }

    pub(in crate::scanner) fn check_pixels(
        self,
        [width, height]: [u32; 2],
    ) -> Result<(), PageLimitExceeded> {
        if u64::from(width) * u64::from(height) > self.pixels.get() {
            return Err(PageLimitExceeded::Pixels(self.pixels));
        }
        Ok(())
    }
}

impl Default for PageLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_defaults_and_wide_dimensions_do_not_round_or_wrap() {
        let limits = PageLimits::DEFAULT;
        limits.check_input(1_000_000_000).unwrap();
        limits.check_pixels([25_000, 10_000]).unwrap();
        assert_eq!(
            limits.check_input(1_000_000_001),
            Err(PageLimitExceeded::Input(limits.bytes))
        );
        for dimensions in [[25_000, 10_001], [u32::MAX, u32::MAX]] {
            assert_eq!(
                limits.check_pixels(dimensions),
                Err(PageLimitExceeded::Pixels(limits.pixels))
            );
        }
    }
}
