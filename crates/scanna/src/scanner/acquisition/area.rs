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
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl ScanArea {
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
        area.valid().then_some(area).ok_or(ScannerError::Area)
    }

    /// Identifies a standard sheet in either orientation, ignoring the upper-left offset.
    ///
    /// Other sizes keep their exact dimensions as a custom format.
    pub fn paper_format(self) -> crate::PaperFormat {
        use crate::PaperFormat;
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
        let mm = |pixels, resolution| {
            (f64::from(pixels) * MILLIMETERS_PER_INCH / f64::from(resolution)) as f32
        };
        let area = Self {
            left: mm(left, x),
            top: mm(top, y),
            width: mm(width, x),
            height: mm(height, y),
        };
        (area.pixels(dpi)? == bounds)
            .then_some(area)
            .ok_or(ScannerError::Area)
    }

    /// Checks that every edge is finite and that the rectangle has positive area.
    pub fn valid(self) -> bool {
        self.left >= 0.
            && self.top >= 0.
            && self.width > 0.
            && self.height > 0.
            && (self.left + self.width).is_finite()
            && (self.top + self.height).is_finite()
    }

    /// Converts the origin and size to integer device units at the specified resolution.
    ///
    /// # Errors
    ///
    /// Invalid dimensions, invalid resolutions and empty or oversized raster windows fail.
    pub fn pixels(self, [x, y]: [f32; 2]) -> Result<[u32; 4], ScannerError> {
        if !self.valid() || ![x, y].iter().all(|dpi| dpi.is_finite() && *dpi > 0.) {
            return Err(ScannerError::Area);
        }
        let edge = |mm: f32, dpi: f32| -> Result<u32, ScannerError> {
            let value = (f64::from(mm) * f64::from(dpi) / MILLIMETERS_PER_INCH).round();
            if value > f64::from(i32::MAX) {
                return Err(ScannerError::Area);
            }
            Ok(value as u32)
        };
        let left = edge(self.left, x)?;
        let top = edge(self.top, y)?;
        let width = edge(self.left + self.width, x)? - left;
        let height = edge(self.top + self.height, y)? - top;
        if width == 0 || height == 0 {
            return Err(ScannerError::Area);
        }
        Ok([left, top, width, height])
    }

    pub(in crate::scanner) fn within(
        self,
        size: [u32; 2],
        dpi: [f32; 2],
    ) -> Result<[u32; 4], ScannerError> {
        let [x, y, w, h] = self.pixels(dpi)?;
        if x + w > size[0] || y + h > size[1] {
            return Err(ScannerError::Area);
        }
        Ok([x, y, w, h])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PaperFormat;

    #[test]
    fn standard_sheets_survive_rotation_and_offsets() {
        for paper in PaperFormat::PRESETS {
            let Some([width, height]) = paper.millimeters() else {
                assert!(ScanArea::from_paper(paper).is_err());
                continue;
            };
            let mut area = ScanArea::from_paper(paper).unwrap();
            assert_eq!([area.width, area.height], [width, height]);
            area.left = 4.;
            area.top = 9.;
            let wide = area.transposed();
            assert_eq!(
                [wide.left, wide.top, wide.width, wide.height],
                [4., 9., height, width]
            );
            assert_eq!(wide.paper_format(), paper);
            assert_eq!(wide.transposed(), area);
        }
        let custom = |width_mm| PaperFormat::Custom {
            width_mm,
            height_mm: 100.,
        };
        assert_eq!(
            ScanArea::from_paper(custom(91.)).unwrap().paper_format(),
            custom(91.)
        );
        for width in [0., -1., f32::NAN, f32::INFINITY] {
            assert!(ScanArea::from_paper(custom(width)).is_err());
        }
    }

    #[test]
    fn the_pixel_window_round_trips_at_scan_and_preview_resolutions() {
        for dpi in [[96., 96.], [150., 300.], [600., 1200.], [203., 101.]] {
            let bounds = [731, 48, 427, 169];
            let area = ScanArea::from_pixels(bounds, dpi).unwrap();
            assert_eq!(area.pixels(dpi).unwrap(), bounds);
            assert_eq!(
                area.pixels(dpi.map(|axis| axis * 2.)).unwrap(),
                bounds.map(|n| n * 2)
            );
        }
        for dpi in [0., -1., f32::INFINITY, f32::NAN] {
            assert!(ScanArea::from_pixels([0, 0, 1, 1], [dpi, 300.]).is_err());
        }
        for bounds in [[0, 0, 1, 0], [u32::MAX, 0, 10, 4], [1 << 29, 0, 1, 42]] {
            assert!(ScanArea::from_pixels(bounds, [300., 600.]).is_err());
        }
    }

    #[test]
    fn edges_scale_independently_for_non_square_pixels() {
        let area = ScanArea {
            left: 25.4,
            top: 12.7,
            width: 50.8,
            height: 25.4,
        };
        assert_eq!(area.pixels([300., 600.]).unwrap(), [300, 300, 600, 600]);
        assert!(area.within([899, 900], [300., 600.]).is_err());
        assert!(area.pixels([0., 300.]).is_err());
        assert!(
            !ScanArea {
                width: f32::INFINITY,
                ..area
            }
            .valid()
        );
    }
}
