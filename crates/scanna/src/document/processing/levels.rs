use image::{Pixel, Rgb};
use serde::{Deserialize, Serialize};

use super::{
    defaults::{AUTO_TAIL, LUMA_SCALE, LUMA_WEIGHTS, PERCENT},
    histogram,
    sample::{Color, Sample},
};

/// Tone curve, exposure and chroma adjustments for color scans.
///
/// Black, white, curve coordinates and channel shifts use a common scale of 0 to 255.
/// A step spans 257 sample values on 16-bit input.
/// Intermediate samples retain their precision during interpolation.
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
            white: u8::MAX,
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

    fn interpolate<T: Sample>(&self, x: i32) -> i32 {
        if self.curve.is_empty() {
            return x;
        }
        let next = self
            .curve
            .partition_point(|p| i32::from(p[0]) * T::UNIT < x);
        let [x1, y1] = self
            .curve
            .get(next)
            .copied()
            .unwrap_or([u8::MAX; 2])
            .map(|v| i32::from(v) * T::UNIT);
        if x == x1 {
            return y1;
        }
        let [x0, y0] = self.curve[..next]
            .last()
            .copied()
            .unwrap_or_default()
            .map(|v| i32::from(v) * T::UNIT);
        let t = f64::from(x - x0) / f64::from(x1 - x0);
        (f64::from(y0) + f64::from(y1 - y0) * t).round() as i32
    }

    fn channel_table<T: Sample>(&self, [lo, hi]: [i32; 2], shift: i16) -> Vec<i32> {
        let [lo, hi] = if lo < hi { [lo, hi] } else { [0, T::WHITE] };
        let bias = (i32::from(shift) - i32::from(self.black)) * T::UNIT;
        let span = f64::from(i32::from(self.white - self.black) * T::UNIT);
        let exponent = f64::from(PERCENT) / f64::from(self.gamma);
        (0..=T::WHITE)
            .map(|value| {
                let scaled = f64::from(value - lo) * f64::from(T::WHITE) / f64::from(hi - lo);
                let fixed = ((scaled + f64::from(bias)) / span).clamp(0., 1.);
                let gamma = fixed.powf(exponent);
                self.interpolate::<T>((gamma * f64::from(T::WHITE)).round() as i32)
            })
            .collect()
    }

    pub(super) fn apply<T: Sample>(&self, image: &mut Color<T>)
    where
        Rgb<T>: Pixel<Subpixel = T>,
    {
        if *self == Self::default() {
            return;
        }
        let bounds = if self.automatic {
            histogram::bounds(image, AUTO_TAIL)
        } else {
            [[0, T::WHITE]; 3]
        };
        let tables: [_; 3] = std::array::from_fn(|channel| {
            self.channel_table::<T>(bounds[channel], self.channels[channel])
        });
        let [r, g, b] = LUMA_WEIGHTS;
        for pixel in image.pixels_mut() {
            let rgb: [i32; 3] = std::array::from_fn(|i| tables[i][pixel[i].into() as usize]);
            let [red, green, blue] = rgb;
            let luma = (r * red + g * green + b * blue + LUMA_SCALE / 2) / LUMA_SCALE;
            pixel.0 = rgb.map(|c| T::clip(c + (c - luma) * i32::from(self.saturation) / PERCENT));
        }
        if self.hue != 0 {
            T::rotate_hue(image, self.hue);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;
    #[test]
    fn identity_curve_retains_every_integer_sample() {
        let mut ramp = Color::from_fn(256, 256, |x, y| Rgb([(y * 256 + x) as u16; 3]));
        let expected = ramp.clone();
        let levels = Levels {
            curve: vec![[0, 0], [64, 64], [127, 127], [238, 238], [255, 255]],
            ..Default::default()
        };
        levels.apply(&mut ramp);
        assert!(ramp == expected);
    }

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
