use image::RgbImage;
use serde::{Deserialize, Serialize};

const MID: i32 = 128;
const MAX: u8 = u8::MAX;
const LEVELS: usize = MAX as usize + 1;
const TAIL_FRACTION: usize = 200;
const HUNDRED: f32 = 100.;

/// Tone curve, exposure and chroma adjustments for color scans.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Levels {
    /// Stretch the central 99 percent of each channel before applying manual levels.
    pub automatic: bool,
    /// Input value that maps to black.
    pub black: u8,
    /// Input value that maps to white.
    pub white: u8,
    /// Positive gamma in hundredths, with 100 representing a linear curve.
    pub gamma: u16,
    /// Relative saturation adjustment from -100 to 100 percent.
    pub saturation: i16,
    /// Hue rotation in degrees from -180 to 180.
    pub hue: i16,
    /// Strictly increasing input coordinates paired with their output values.
    pub curve: Vec<[u8; 2]>,
    /// Independent red, green and blue shifts in eight-bit units.
    pub channels: [i16; 3],
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            automatic: false,
            black: 0,
            white: MAX,
            gamma: 100,
            saturation: 0,
            hue: 0,
            curve: Vec::new(),
            channels: [0; 3],
        }
    }
}

impl Levels {
    /// Validates the input range and every control point before decoding.
    pub fn valid(&self) -> bool {
        self.black < self.white
            && self.gamma > 0
            && self.gamma <= 1000
            && (-100..=100).contains(&self.saturation)
            && (-180..=180).contains(&self.hue)
            && self.channels.iter().all(|v| (-255..=255).contains(v))
            && self.curve.windows(2).all(|p| p[0][0] < p[1][0])
    }

    fn interpolate(&self, x: u8) -> u8 {
        let mut a = [0, 0];
        for &b in self.curve.iter().chain(std::iter::once(&[MAX, MAX])) {
            if x == b[0] {
                return b[1];
            }
            if x < b[0] {
                let t = f32::from(x - a[0]) / f32::from(b[0] - a[0]);
                return (f32::from(a[1]) * (1. - t) + f32::from(b[1]) * t).round() as u8;
            }
            a = b;
        }
        x
    }

    fn channel_table(&self, [minimum, maximum]: [u8; 2], shift: i16) -> [u8; LEVELS] {
        std::array::from_fn(|value| {
            let scaled =
                (value as f32 - f32::from(minimum)) * f32::from(MAX) / f32::from(maximum - minimum);
            let fixed = ((scaled + f32::from(shift) - f32::from(self.black))
                / f32::from(self.white - self.black))
            .clamp(0., 1.);
            let gamma = fixed.powf(HUNDRED / f32::from(self.gamma));
            self.interpolate((gamma * f32::from(MAX)).round() as u8)
        })
    }

    pub(super) fn apply(&self, image: &mut RgbImage) {
        if *self == Self::default() {
            return;
        }
        let bounds = if self.automatic {
            percentiles(image)
        } else {
            [[0, MAX]; 3]
        };
        let tables: [_; 3] = std::array::from_fn(|channel| {
            self.channel_table(bounds[channel], self.channels[channel])
        });
        for pixel in image.pixels_mut() {
            let rgb: [i32; 3] =
                std::array::from_fn(|i| i32::from(tables[i][usize::from(pixel[i])]));
            // Fixed-point Rec. 709 luminance with coefficients summing to 256.
            let luma = (54 * rgb[0] + 183 * rgb[1] + 19 * rgb[2] + MID) >> 8;
            pixel.0 = rgb
                .map(|c| (c + (c - luma) * i32::from(self.saturation) / 100).clamp(0, 255) as u8);
        }
        if self.hue != 0 {
            image::imageops::colorops::huerotate_in_place(image, i32::from(self.hue));
        }
    }
}

fn percentiles(image: &RgbImage) -> [[u8; 2]; 3] {
    let mut hist = [[0_usize; LEVELS]; 3];
    for pixel in image.pixels() {
        for (samples, c) in hist.iter_mut().zip(pixel.0) {
            samples[usize::from(c)] += 1;
        }
    }
    let discard = image.pixels().len() / TAIL_FRACTION;
    hist.map(|bins| {
        let mut count = 0;
        let lo = (0..=MAX)
            .find(|&v| {
                count += bins[usize::from(v)];
                count > discard
            })
            .unwrap_or(0);
        count = 0;
        let hi = (0..=MAX)
            .rev()
            .find(|&v| {
                count += bins[usize::from(v)];
                count > discard
            })
            .unwrap_or(MAX);
        if lo < hi { [lo, hi] } else { [0, MAX] }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    #[test]
    fn levels_span_the_range_and_honor_piecewise_interpolation() {
        let mut img = RgbImage::from_fn(3, 1, |x, _| Rgb([50 + 50 * x as u8; 3]));
        let levels = Levels {
            automatic: true,
            curve: vec![[0, 0], [128, 88], [255, 255]],
            ..Default::default()
        };
        levels.apply(&mut img);
        assert_eq!(img.as_raw(), &[0, 0, 0, 88, 88, 88, 255, 255, 255]);
        assert!(
            !Levels {
                curve: vec![[16, 24], [16, 250]],
                ..Default::default()
            }
            .valid()
        );
    }
}
