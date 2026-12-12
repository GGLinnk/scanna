use super::ScannerError;
use serde::{Deserialize, Serialize};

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
            let value = (f64::from(mm) * f64::from(dpi) / 25.4).round();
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
