/// Device and driver settings for one acquisition or a flatbed preview.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScanRequest {
    /// Identifier returned by native discovery or AirScan.
    pub scanner_id: String,
    /// Source identifier, including the requested feeder mode.
    pub source_id: String,
    /// Resolution in dots per inch, if configurable.
    pub resolution: Option<i32>,
    /// Driver color code, if configurable.
    pub color: Option<i32>,
    /// Brightness in source-specific units.
    pub brightness: Option<i32>,
    /// Contrast in source-specific units.
    pub contrast: Option<i32>,
    /// Optional physical acquisition bounds, independent of subsequent page crops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<super::ScanArea>,
    /// Simplex or duplex for a feeder, absent on a flatbed or file source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feeder_duplex: Option<bool>,
    /// Maximum number of faces to acquire before processing, including blank sides.
    /// Leave unset to transfer the whole stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_limit: Option<u32>,
    /// Request a preview without consuming a feeder batch.
    pub preview: bool,
}

impl ScanRequest {
    /// Checks that a feeder can stop at the requested sheet boundary.
    /// WIA represents the page count with a signed 32-bit property.
    pub fn valid_limit(&self) -> bool {
        self.page_limit.is_none_or(|pages| {
            !self.preview
                && (1..=i32::MAX as u32).contains(&pages)
                && self
                    .feeder_duplex
                    .is_some_and(|duplex| !duplex || pages.is_multiple_of(2))
        })
    }

    /// Reject stale feeder metadata before telling the driver to advance paper.
    pub(in crate::scanner) fn verify_feed(
        &self,
        feeder: bool,
        duplex: bool,
    ) -> Result<(), crate::ScannerError> {
        if self.feeder_duplex.is_some() && self.feeder_duplex != feeder.then_some(duplex) {
            return Err(crate::ScannerError::SourceMissing);
        }
        Ok(())
    }

    pub(in crate::scanner) fn at_limit(&self, count: usize) -> bool {
        self.page_limit.is_some_and(|pages| count >= pages as usize)
    }
}
