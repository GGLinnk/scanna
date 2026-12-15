use super::AirScanTimeouts;
use crate::scanner::{AIRSCAN_GRAY16, AIRSCAN_RGB48};
use std::{num::NonZeroU32, time::Duration};

impl AirScanTimeouts {
    /// Built-in limits for AirScan responses and page transfers.
    pub const DEFAULT: Self = Self {
        header_seconds: NonZeroU32::new(60).unwrap(),
        page_seconds: NonZeroU32::new(90).unwrap(),
    };
}

pub(super) const CANCEL_POLL: Duration = Duration::from_millis(50);
pub(super) const INITIAL_DELAY: Duration = Duration::from_millis(250);
pub(super) const MAX_DELAY: Duration = Duration::from_secs(2);
pub(super) const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
pub(super) const CONTROL_TIMEOUT: Duration = Duration::from_secs(90);
pub(super) const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;
pub(super) const MAX_PAGE_BYTES: u64 = 512 * 1024 * 1024;
pub(super) const MAX_TRUST_BYTES: u64 = 256 * 1024;

pub(super) const MAX_ORIGINS: usize = 64;

pub(super) const INPUTS: [(&str, &str, &str); 3] = [
    ("PlatenInputCaps", "platen", "Flatbed"),
    ("AdfSimplexInputCaps", "adf", "Document feeder"),
    (
        "AdfDuplexInputCaps",
        "duplex",
        "Document feeder (two-sided)",
    ),
];
pub(super) const MAX_NAMED_DEPTH_MODES: usize = 2;
pub(super) const COLORS: [(&str, i32, &str); 5] = [
    ("RGB24", 3, "RGB"),
    ("Grayscale8", 2, "Gray"),
    ("BlackAndWhite1", 0, "B&W"),
    ("RGB48", AIRSCAN_RGB48, "RGB 16"),
    ("Grayscale16", AIRSCAN_GRAY16, "Gray 16"),
];
pub(super) const FORMATS: [&str; 4] = ["image/jpeg", "image/png", "image/tiff", "image/bmp"];
pub(super) const REGION_DPI: i32 = 300;
