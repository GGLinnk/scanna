use image::{Pixel, Rgb};

use super::{
    defaults::{DUST_HEAVY, DUST_LIGHT, DUST_MEDIUM, FULL_WEIGHT, MEDIAN_INDEX},
    sample::{Color, Sample},
};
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
    fn strength(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Light => 1,
            Self::Medium => 2,
            Self::Heavy => 3,
        }
    }

    pub(super) fn filter<T: Sample>(image: &mut Color<T>, grain: Self, dust: Self)
    where
        Rgb<T>: Pixel<Subpixel = T>,
    {
        if (grain == Self::Off && dust == Self::Off) || image.is_empty() {
            return;
        }
        let threshold = match dust {
            Self::Off => T::WHITE,
            Self::Light => DUST_LIGHT * T::UNIT,
            Self::Medium => DUST_MEDIUM * T::UNIT,
            Self::Heavy => DUST_HEAVY * T::UNIT,
        };
        let width = image.width() as usize;
        let (pixels, _) = image.as_mut().as_chunks_mut::<3>();
        // Copy two unfiltered rows and repeat boundary samples at the page edges.
        let mut above = pixels[..width].to_vec();
        let mut center = above.clone();
        let mut remaining = pixels;
        while !remaining.is_empty() {
            let (output, rest) = remaining.split_at_mut(width);
            center.copy_from_slice(output);
            let below = rest.get(..width).unwrap_or(&center);
            for (x, pixel) in output.iter_mut().enumerate() {
                let left = x.saturating_sub(1);
                let right = (x + 1).min(width - 1);
                let median: [i32; 3] = std::array::from_fn(|i| {
                    let mut kernel = [&above[..], &center, below]
                        .map(|row| [row[left][i], row[x][i], row[right][i]]);
                    let (_, mid, _) = kernel.as_flattened_mut().select_nth_unstable(MEDIAN_INDEX);
                    (*mid).into()
                });
                let source = pixel.map(Into::<i32>::into);
                let isolated = source
                    .into_iter()
                    .zip(median)
                    .all(|(a, b)| (a - b).abs() > threshold);
                let weight = if isolated {
                    FULL_WEIGHT
                } else {
                    grain.strength()
                };
                *pixel = std::array::from_fn(|i| {
                    let blend = source[i] * (FULL_WEIGHT - weight) + median[i] * weight;
                    T::clip((blend + FULL_WEIGHT / 2) / FULL_WEIGHT)
                });
            }
            std::mem::swap(&mut above, &mut center);
            remaining = rest;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    #[test]
    fn two_row_filter_matches_the_padded_median_at_edges_and_on_single_rows() {
        for (width, height) in [(1, 1), (7, 1), (1, 9), (24, 27)] {
            let mut image = RgbImage::from_fn(width, height, |x, y| {
                Rgb([(x * y * 43) as u8, (x * 95) as u8, (y * 107) as u8])
            });
            let expected = imageproc::filter::median_filter(&image, 1, 1);
            let original = image.clone();
            Reduction::filter(&mut image, Reduction::Medium, Reduction::Off);
            for ((p, q), actual) in original.pixels().zip(expected.pixels()).zip(image.pixels()) {
                for i in 0..3 {
                    assert_eq!(
                        actual[i],
                        (u16::from(p[i]) + u16::from(q[i])).div_ceil(2) as u8
                    );
                }
            }
        }
    }

    #[test]
    fn dust_threshold_uses_the_low_byte_of_each_channel() {
        let mut image = Color::from_pixel(5, 3, Rgb([1200_u16; 3]));
        image[(1, 1)] = Rgb([1200 + 48 * 257; 3]);
        image[(3, 1)] = Rgb([1201 + 48 * 257; 3]);
        Reduction::filter(&mut image, Reduction::Off, Reduction::Heavy);
        assert_eq!(image[(1, 1)], Rgb([1200 + 48 * 257; 3]));
        assert_eq!(image[(3, 1)], Rgb([1200; 3]));
    }
}
