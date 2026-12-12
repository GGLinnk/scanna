use super::{
    Levels,
    sample::{Color, Sample},
};
use image::{Pixel, Rgb};
use serde::{Deserialize, Serialize};

/// Color response selected for a photographic original.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Film {
    /// Preserve the source response.
    #[default]
    Off,
    /// Normalize each channel before inverting to compensate for a tinted film base.
    ColorNegative,
    /// Invert a monochrome negative after stretching its density range.
    MonoNegative,
    /// Lift shadows on a positive transparency.
    Slide,
}

impl Film {
    pub(super) fn apply<T: Sample>(self, image: &mut Color<T>)
    where
        Rgb<T>: Pixel<Subpixel = T>,
    {
        if self == Self::Off {
            return;
        }
        if self == Self::MonoNegative {
            for p in image.pixels_mut() {
                p.0 = [p.to_luma()[0]; 3];
            }
        }
        let levels = Levels {
            automatic: true,
            gamma: if self == Self::Slide { 120 } else { 100 },
            ..Default::default()
        };
        levels.apply(image);
        if matches!(self, Self::MonoNegative | Self::ColorNegative) {
            image::imageops::invert(image);
        }
    }
}
