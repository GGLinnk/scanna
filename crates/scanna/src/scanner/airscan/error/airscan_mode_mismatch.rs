use std::fmt;

/// The scanner returned a different sample layout during a high-depth transfer.
///
/// Scanna retains the received face before reporting this error.
/// See [super::NetworkError::mode_mismatch] for access from a scan report.
#[derive(Debug, PartialEq, Eq)]
pub struct AirScanModeMismatch {
    /// One-based position of the affected face in this scan.
    pub page: usize,
    /// Requested color code, either [crate::scanner::AIRSCAN_GRAY16] or [crate::scanner::AIRSCAN_RGB48].
    pub requested_mode: i32,
    /// Number of bits in each sample of the received image.
    pub bits_per_channel: u16,
    /// Whether the received image has color channels.
    pub has_color_channels: bool,
}

impl fmt::Display for AirScanModeMismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let channels = if self.has_color_channels {
            "RGB"
        } else {
            "grayscale"
        };
        write!(
            formatter,
            "Page {} arrived as {}-bit {channels}. The requested mode was {}.",
            self.page,
            self.bits_per_channel,
            crate::scanner::color_label(self.requested_mode)
        )
    }
}

impl std::error::Error for AirScanModeMismatch {}
