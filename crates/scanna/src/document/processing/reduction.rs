use image::RgbImage;
use serde::{Deserialize, Serialize};

/// Strength of the median filter for grain or isolated dust.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reduction {
    /// Leave pixels untouched.
    #[default]
    Off,
    /// Apply a light correction.
    Light,
    /// Apply a balanced correction.
    Medium,
    /// Apply the strongest correction.
    Heavy,
}

impl Reduction {
    fn strength(self) -> u16 {
        match self {
            Self::Off => 0,
            Self::Light => 1,
            Self::Medium => 2,
            Self::Heavy => 3,
        }
    }

    pub(super) fn filter(image: &mut RgbImage, grain: Self, dust: Self) {
        if grain == Self::Off && dust == Self::Off {
            return;
        }
        let median = imageproc::filter::median_filter(image, 1, 1);
        let threshold = match dust {
            Self::Off => u8::MAX,
            Self::Light => 140,
            Self::Medium => 96,
            Self::Heavy => 48,
        };
        for (src, filtered) in image.pixels_mut().zip(median.pixels()) {
            let isolated = src
                .0
                .into_iter()
                .zip(filtered.0)
                .all(|(a, b)| a.abs_diff(b) > threshold);
            let weight = if isolated { 4 } else { grain.strength() };
            for (channel, corrected) in src.0.iter_mut().zip(filtered.0) {
                *channel =
                    ((u16::from(*channel) * (4 - weight) + u16::from(corrected) * weight + 2) / 4)
                        as u8;
            }
        }
    }
}
