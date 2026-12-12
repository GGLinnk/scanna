use crate::document::DocumentError;
use image::{DynamicImage, imageops::FilterType};
use serde::{Deserialize, Serialize};

/// Aspect-preserving output bounds in pixels.
///
/// One dimension fixes that axis and both dimensions fit the page within a box.
/// Two absent bounds keep the rendered dimensions.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Resize {
    /// Horizontal bound.
    pub width: Option<u32>,
    /// Vertical bound.
    pub height: Option<u32>,
}

impl Resize {
    /// Maximum length of a requested edge.
    pub const MAX_EDGE: u32 = 65_535;
    /// Maximum number of pixels in a resized output page.
    pub const MAX_PIXELS: u64 = 100_000_000;

    /// Checks limits that can be verified before an input image is available.
    pub fn valid(self) -> bool {
        [self.width, self.height]
            .into_iter()
            .flatten()
            .all(|edge| (1..=Self::MAX_EDGE).contains(&edge))
    }

    /// Computes the largest proportional image fitting the requested bounds.
    ///
    /// # Errors
    ///
    /// Empty input, invalid settings and excessive output dimensions are rejected.
    pub fn dimensions(self, [w, h]: [u32; 2]) -> Result<[u32; 2], DocumentError> {
        if w == 0 || h == 0 || !self.valid() {
            return Err(DocumentError::InvalidProcessing);
        }
        let ratio = |limit: Option<u32>, edge: u32| {
            limit.map_or(f64::INFINITY, |v| f64::from(v) / f64::from(edge))
        };
        let scale = ratio(self.width, w).min(ratio(self.height, h));
        if !scale.is_finite() {
            return Ok([w, h]);
        }
        let size = [w, h].map(|edge| (f64::from(edge) * scale).round().max(1.) as u32);
        if size.into_iter().any(|edge| edge > Self::MAX_EDGE)
            || u64::from(size[0]) * u64::from(size[1]) > Self::MAX_PIXELS
        {
            return Err(DocumentError::InvalidProcessing);
        }
        Ok(size)
    }

    pub(super) fn apply(
        self,
        image: DynamicImage,
        dpi: &mut Option<[f32; 2]>,
    ) -> Result<DynamicImage, DocumentError> {
        let original = [image.width(), image.height()];
        let target = self.dimensions(original)?;
        if original == target {
            return Ok(image);
        }
        if let Some(axes) = dpi {
            for axis in 0..2 {
                axes[axis] *= target[axis] as f32 / original[axis] as f32;
            }
        }
        Ok(image.resize_exact(target[0], target[1], FilterType::Lanczos3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proportional_bounds_do_not_stretch_images_or_overflow_the_budget() {
        let mut size = Resize {
            width: Some(320),
            height: Some(180),
        };
        assert_eq!(size.dimensions([600, 400]).unwrap(), [270, 180]);
        size.height = None;
        assert_eq!(size.dimensions([40, 20]).unwrap(), [320, 160]);
        assert!(size.dimensions([1, 2000]).is_err());
        size.width = Some(20_000);
        assert!(size.dimensions([100, 100]).is_err());
    }
}
