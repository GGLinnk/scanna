mod channel;
mod image_histogram;
pub use channel::ChannelHistogram;
pub use image_histogram::ImageHistogram;

use image::{Pixel, Rgb};

use super::{
    defaults::WHITE_TAIL,
    sample::{Color, Sample},
};

// Keep all 65,536 possible bins off the application and scanner thread stacks.
pub(super) fn bounds<T: Sample>(image: &Color<T>, tail: usize) -> [[i32; 2]; 3]
where
    Rgb<T>: Pixel<Subpixel = T>,
{
    let bins = counts(image, |_| {});
    let discard = image.pixels().len() / tail;
    bounds_after_discard::<T>(bins, discard)
}

fn counts<T: Sample>(image: &Color<T>, mut observe: impl FnMut([i32; 3])) -> [Vec<usize>; 3]
where
    Rgb<T>: Pixel<Subpixel = T>,
{
    let mut bins: [_; 3] = std::array::from_fn(|_| vec![0_usize; T::WHITE as usize + 1]);
    for pixel in image.pixels() {
        let channels = pixel.0.map(Into::into);
        observe(channels);
        for (histogram, sample) in bins.iter_mut().zip(channels) {
            histogram[sample as usize] += 1;
        }
    }
    bins
}

fn bounds_after_discard<T: Sample>(bins: [Vec<usize>; 3], discard: usize) -> [[i32; 2]; 3] {
    bins.map(|histogram| {
        let mut count = 0;
        let lo = histogram.iter().position(|&n| {
            count += n;
            count > discard
        });
        count = 0;
        let hi = histogram.iter().rposition(|&n| {
            count += n;
            count > discard
        });
        [
            lo.unwrap_or_default() as i32,
            hi.map_or(T::WHITE, |i| i as i32),
        ]
    })
}

pub(super) fn balance<T: Sample>(image: &mut Color<T>)
where
    Rgb<T>: Pixel<Subpixel = T>,
{
    let whites = bounds(image, WHITE_TAIL).map(|[_, high]| if high > 0 { high } else { T::WHITE });
    for pixel in image.pixels_mut() {
        for (channel, white) in pixel.0.iter_mut().zip(whites) {
            let value: i32 = (*channel).into();
            let scaled = value.min(white) as u32 * T::WHITE as u32 / white as u32;
            *channel = T::clip(scaled as i32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::processing::defaults::AUTO_TAIL;

    #[test]
    fn thresholds_distinguish_neighbors_within_an_eight_bit_step() {
        let mut image = Color::from_fn(200, 1, |x, _| Rgb([12000 + x as u16, 0, u16::MAX]));
        assert_eq!(
            bounds(&image, AUTO_TAIL),
            [[12001, 12198], [0, 0], [65535, 65535]]
        );
        balance(&mut image);
        let expected = |v: u32| (v * 65535 / 12197).min(65535) as u16;
        for (x, _, pixel) in image.enumerate_pixels() {
            assert_eq!(pixel.0, [expected(12000 + x), 0, 65535]);
        }
    }

    #[test]
    fn balance_ignores_a_single_bright_outlier_on_a_black_channel() {
        let mut image = Color::from_pixel(100, 1, Rgb([0_u8, 150, 200]));
        image[(0, 0)] = Rgb([128, 75, 100]);
        balance(&mut image);
        assert_eq!(image[(0, 0)].0, [128, 127, 127]);
        assert_eq!(image[(1, 0)].0, [0, 255, 255]);
    }
}
