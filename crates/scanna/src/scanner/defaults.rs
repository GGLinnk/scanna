use super::{PageLimits, ScanLimits};
use std::num::{NonZeroU32, NonZeroU64};

pub(super) const MEBIBYTE: u64 = 1024 * 1024;

impl PageLimits {
    /// Allow up to 1,000,000,000 input bytes and 250,000,000 decoded pixels.
    pub const DEFAULT: Self = Self {
        bytes: NonZeroU64::new(1_000_000_000).unwrap(),
        pixels: NonZeroU64::new(250_000_000).unwrap(),
    };
}

impl ScanLimits {
    /// Allow up to 500 physical sides and 4 GiB of decoded pages per acquisition.
    pub const DEFAULT: Self = Self {
        sides: NonZeroU32::new(500).unwrap(),
        mebibytes: NonZeroU32::new(4096).unwrap(),
    };
}

/// Preferred document resolution when a driver returns an unset value.
pub(super) const DOCUMENT_DPI: i32 = 300;

/// Low-resolution flatbed overview.
pub(super) const OVERVIEW_DPI: i32 = 96;

/// AirScan RGB48, with sixteen bits per red, green and blue sample.
pub const AIRSCAN_RGB48: i32 = -48;

/// AirScan Grayscale16, with sixteen bits per grayscale sample.
pub const AIRSCAN_GRAY16: i32 = -16;
