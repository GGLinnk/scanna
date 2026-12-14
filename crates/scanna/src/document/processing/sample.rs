//! Integer scan channels share the profile scale while retaining their native range.

use image::{ImageBuffer, Rgb};

use super::defaults::{BYTE_MAX, HUE_GREEN, HUE_LUMA, LUMA_SCALE, LUMA_WEIGHTS, WORD_UNIT};

pub(super) fn luma([red, green, blue]: [i32; 3]) -> i32 {
    let [r, g, b] = LUMA_WEIGHTS;
    (r * red + g * green + b * blue + LUMA_SCALE / 2) / LUMA_SCALE
}

pub(super) type Color<T> = ImageBuffer<Rgb<T>, Vec<T>>;

pub(super) trait Sample: image::Primitive + Ord + Into<i32> + 'static {
    const UNIT: i32;
    const WHITE: i32 = BYTE_MAX * Self::UNIT;

    fn clip(value: i32) -> Self;
    fn rotate_hue(image: &mut Color<Self>, degrees: i16)
    where
        Rgb<Self>: image::Pixel<Subpixel = Self>;
}

impl Sample for u8 {
    const UNIT: i32 = 1;

    fn clip(value: i32) -> Self {
        value.clamp(0, Self::WHITE) as Self
    }

    fn rotate_hue(image: &mut Color<Self>, degrees: i16) {
        image::imageops::colorops::huerotate_in_place(image, i32::from(degrees));
    }
}

impl Sample for u16 {
    const UNIT: i32 = WORD_UNIT;

    fn clip(value: i32) -> Self {
        value.clamp(0, Self::WHITE) as Self
    }

    fn rotate_hue(image: &mut Color<Self>, degrees: i16) {
        // The image crate clips hue rotations at 255 even for 16-bit input.
        // Express the SVG hue matrix around luminance so neutral samples stay neutral.
        let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
        let [lr, lg, lb] = HUE_LUMA;
        let [gr, gg, gb] = HUE_GREEN;
        for pixel in image.pixels_mut() {
            let [r, g, b] = pixel.0.map(f64::from);
            let y = lr * r + lg * g + lb * b;
            let turn = [b - y, gr * r + gg * g + gb * b, y - r];
            pixel.0 = std::array::from_fn(|i| {
                let v = f64::from(pixel[i]);
                Self::clip((y + (v - y) * cos + turn[i] * sin).round() as i32)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue_keeps_all_gray_steps_and_rotates_red_toward_green() {
        let mut ramp = Color::from_fn(256, 256, |x, y| Rgb([(y * 256 + x) as u16; 3]));
        let expected = ramp.clone();
        u16::rotate_hue(&mut ramp, 35);
        assert_eq!(ramp, expected);
        let mut red = Color::from_pixel(1, 1, Rgb([u16::MAX, 0, 0]));
        u16::rotate_hue(&mut red, 90);
        assert_eq!(
            red[(0, 0)],
            Rgb([0, (0.356 * 65535.0_f64).round() as u16, 0])
        );
    }
}
