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
    /// Returns resolution, color, brightness and contrast in [crate::Source::request] order.
    pub fn settings(&self) -> [Option<i32>; 4] {
        [self.resolution, self.color, self.brightness, self.contrast]
    }

    /// Estimates the scan rectangle in pixels at the chosen device resolution.
    ///
    /// The order is left, top, width, height. Full bed, unknown DPI or a pending edge returns `None`.
    /// This does not open the driver. Physical devices check their own limits during setup.
    ///
    /// # Errors
    ///
    /// Rejects invalid or unrepresentable rectangles, including ones outside the sample image.
    pub fn area_pixels(&self) -> Result<Option<[u32; 4]>, crate::ScannerError> {
        use crate::scanner::sample;
        let Some(area) = self.area else {
            return Ok(None);
        };
        if !area.valid() {
            return Err(crate::ScannerError::Area);
        }
        let Some(dpi) = self.resolution else {
            return Ok(None);
        };
        let axes = [dpi as f32; 2];
        if self.scanner_id == sample::ID {
            area.pixels_within(sample::dimensions(dpi)?, axes).map(Some)
        } else if area.uses_edge() {
            area.pixel_axes(axes)?;
            Ok(None)
        } else {
            area.pixels(axes).map(Some)
        }
    }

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
