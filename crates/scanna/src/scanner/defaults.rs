use super::ScanLimits;
use std::num::NonZeroU32;

pub(super) const MEBIBYTE: u64 = 1024 * 1024;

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
