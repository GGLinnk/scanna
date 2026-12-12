mod length;
mod pixels;

use super::ScannerError;
use serde::{Deserialize, Serialize};

use crate::document::MILLIMETERS_PER_INCH;

/// Physical acquisition rectangle in millimeters, relative to the upper left of the bed.
///
/// The same rectangle can be reused for a low-resolution preview and a final scan.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScanArea {
    /// Distance from the left edge.
    pub left: f32,
    /// Distance from the top edge.
    pub top: f32,
    /// Horizontal extent in millimeters or [ScanArea::TO_EDGE] for the remaining width.
    #[serde(with = "length")]
    pub width: f32,
    /// Vertical extent in millimeters or [ScanArea::TO_EDGE] for the remaining height.
    #[serde(with = "length")]
    pub height: f32,
}

impl ScanArea {
    /// An extent from the requested offset to the far edge of the current source.
    ///
    /// Use only as a width or height. Profiles encode it as `"max"` to distinguish it
    /// from a measured distance. Never add it to an offset or convert it to pixels directly.
    pub const TO_EDGE: f32 = f32::MAX;

    /// A rectangle starting at the origin with both ends determined by the source.
    ///
    /// Override either dimension to limit the scan on just that axis.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::ScanArea;
    ///
    /// let strip = ScanArea { left: 12.7, height: 25.4, ..ScanArea::FULL };
    /// assert_eq!(strip.pixels_within([900, 600], [200., 100.])?, [100, 0, 800, 100]);
    /// # Ok::<(), scanna::ScannerError>(())
    /// ```
    pub const FULL: Self = Self {
        left: 0.,
        top: 0.,
        width: Self::TO_EDGE,
        height: Self::TO_EDGE,
    };

    /// Returns true if either dimension depends on the active source.
    pub fn uses_edge(self) -> bool {
        self.width == Self::TO_EDGE || self.height == Self::TO_EDGE
    }

    /// Starts a physical scan at the top left of a sheet, in portrait for a named size.
    ///
    /// [crate::PaperFormat::Original] has no physical dimensions.
    /// Use an absent [crate::ScanRequest::area] to request the entire source.
    ///
    /// # Errors
    ///
    /// Returns [ScannerError::Area] for unspecified, nonpositive or nonfinite dimensions.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{PaperFormat, ScanArea};
    ///
    /// let area = ScanArea::from_paper(PaperFormat::A6)?.transposed();
    /// assert_eq!(area.pixels([150., 150.])?, [0, 0, 874, 620]);
    /// # Ok::<(), scanna::ScannerError>(())
    /// ```
    pub fn from_paper(paper: crate::PaperFormat) -> Result<Self, ScannerError> {
        let [width, height] = paper.millimeters().ok_or(ScannerError::Area)?;
        let area = Self {
            left: 0.,
            top: 0.,
            width,
            height,
        };
        (area.valid() && !area.uses_edge())
            .then_some(area)
            .ok_or(ScannerError::Area)
    }

    /// Identifies a standard sheet in either orientation, ignoring the upper-left offset.
    ///
    /// An open dimension uses [crate::PaperFormat::Original] until the source resolves it.
    /// Other fixed sizes keep their exact dimensions as a custom format.
    pub fn paper_format(self) -> crate::PaperFormat {
        use crate::PaperFormat;
        if self.uses_edge() {
            return PaperFormat::Original;
        }
        PaperFormat::PRESETS
            .into_iter()
            .find(|paper| {
                paper.millimeters().is_some_and(|size| {
                    size == [self.width, self.height] || size == [self.height, self.width]
                })
            })
            .unwrap_or(PaperFormat::Custom {
                width_mm: self.width,
                height_mm: self.height,
            })
    }

    /// Swaps width and height at the same top-left position.
    pub fn transposed(self) -> Self {
        Self {
            width: self.height,
            height: self.width,
            ..self
        }
    }

    /// Converts left, top, width and height in pixels to a reusable physical rectangle.
    ///
    /// Supply horizontal and vertical dots per inch for the original acquisition.
    /// At a different preview resolution the same physical rectangle scales with the source.
    ///
    /// # Errors
    ///
    /// Rejects invalid resolutions and any rectangle that cannot round-trip at the given DPI.
    pub fn from_pixels(bounds: [u32; 4], dpi: [f32; 2]) -> Result<Self, ScannerError> {
        let [left, top, width, height] = bounds;
        let [x, y] = dpi;
        use pixels::millimeters;
        let area = Self {
            left: millimeters(left, x),
            top: millimeters(top, y),
            width: millimeters(width, x),
            height: millimeters(height, y),
        };
        (area.pixels(dpi)? == bounds)
            .then_some(area)
            .ok_or(ScannerError::Area)
    }

    /// Checks for valid offsets and positive extents before resolving the far edges.
    pub fn valid(self) -> bool {
        let axis = |start: f32, size: f32| {
            (0.0..Self::TO_EDGE).contains(&start)
                && size > 0.
                && (size == Self::TO_EDGE || (start + size).is_finite())
        };
        axis(self.left, self.width) && axis(self.top, self.height)
    }
}

#[cfg(test)]
mod tests;
