//! Inspect the pixels used for output without applying pending scanner settings.

use super::{ChannelHistogram, Color, Sample, counts};
use crate::{
    DocumentError, Page,
    document::processing::{cleanup, sample},
};
use image::{Pixel, Rgb};
use serde::Serialize;

/// Per-channel counts for an edited crop composited over white paper.
///
/// Each channel contains exactly one sample per pixel.
/// Luma uses the same integer weights as the saturation adjustment.
#[derive(Debug, Serialize)]
pub struct ImageHistogram {
    /// Width of the crop in its current reading direction, in pixels.
    pub width: u32,
    /// Height of the crop in its current reading direction, in pixels.
    pub height: u32,
    /// Number of bits per channel, either 8 or 16.
    pub depth: u32,
    /// Total number of pixels in the crop.
    pub pixels: usize,
    /// Brightness derived from the three visible color channels.
    pub luma: ChannelHistogram,
    /// Visible red samples.
    pub red: ChannelHistogram,
    /// Visible green samples.
    pub green: ChannelHistogram,
    /// Visible blue samples.
    pub blue: ChannelHistogram,
}

impl Page {
    /// Counts all pixels in the active crop at the original channel depth.
    ///
    /// Call this on each entry in [Page::output_views] to measure all numbered areas.
    /// Decoding the page may take time on a large image.
    ///
    /// # Errors
    ///
    /// Returns [DocumentError] if the snapshot cannot be read.
    ///
    /// # Examples
    ///
    /// ```
    /// let image = image::GrayImage::from_raw(2, 1, vec![7, 23]).unwrap();
    /// let page = scanna::Page::from_image(image.into(), "Paper".into())?;
    /// let histogram = page.histogram()?;
    /// assert_eq!(histogram.luma.mean(), 15.);
    /// assert_eq!(histogram.red.bins()[7], 1);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn histogram(&self) -> Result<ImageHistogram, DocumentError> {
        let image = self.active_view().render()?;
        Ok(if cleanup::high_depth(&image) {
            ImageHistogram::measure(&cleanup::flatten16(image).into_rgb16())
        } else {
            ImageHistogram::measure(&cleanup::flatten(image))
        })
    }
}

impl ImageHistogram {
    fn measure<T: Sample>(image: &Color<T>) -> Self
    where
        Rgb<T>: Pixel<Subpixel = T>,
    {
        let mut luma = vec![0; T::WHITE as usize + 1];
        let [red, green, blue] = counts(image, |rgb| luma[sample::luma(rgb) as usize] += 1);
        let pixels = image.pixels().len();
        let channel = |bins| ChannelHistogram::from_counts(bins, pixels);
        Self {
            width: image.width(),
            height: image.height(),
            depth: luma.len().ilog2(),
            pixels,
            luma: channel(luma),
            red: channel(red),
            green: channel(green),
            blue: channel(blue),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{AreaIndex, Page};
    use image::{ImageBuffer, Luma, Rgba, RgbaImage};

    #[test]
    fn only_the_active_crop_contributes_and_transparency_uses_white_paper() {
        let image = RgbaImage::from_fn(4, 2, |x, y| match (x, y) {
            (0, 0) => Rgba([255, 0, 0, 255]),
            (1, 0) => Rgba([0, 255, 0, 255]),
            (0, 1) => Rgba([0, 0, 255, 255]),
            (1, 1) => Rgba([0, 0, 0, 0]),
            _ => Rgba([0, 0, 0, 255]),
        });
        let mut sheet = Page::from_image(image.into(), "Book".into()).unwrap();
        sheet.set_areas(&Page::BOOK_SPREAD, AreaIndex(0)).unwrap();
        let first = sheet.histogram().unwrap();
        assert_eq!(
            (first.width, first.height, first.pixels, first.depth),
            (2, 2, 4, 8)
        );
        // Green contributes 183 parts in 256. A full 8-bit channel reaches 182 after rounding.
        for value in [54, 182, 19, 255] {
            assert_eq!(first.luma.bins()[value], 1);
        }
        assert_eq!(first.luma.minimum(), 19);
        assert_eq!(first.luma.maximum(), 255);
        assert_eq!(first.luma.median(), 54);
        assert_eq!(first.luma.mean(), 127.5);
        for channel in [first.red, first.green, first.blue] {
            assert_eq!(channel.bins()[0], 2);
            assert_eq!(channel.bins()[255], 2);
            assert_eq!(channel.columns(), channel.bins());
        }
        sheet.select_area(AreaIndex(1));
        sheet.rotate(true);
        assert_eq!(sheet.histogram().unwrap().luma.bins()[0], 4);
    }

    #[test]
    fn sixteen_bit_samples_keep_every_level_and_the_original_reading_direction() {
        let image = ImageBuffer::from_fn(256, 256, |x, y| Luma([(x + y * 256) as u16]));
        let mut page = Page::from_image(image.into(), "Ramp".into()).unwrap();
        page.rotate(true);
        let before = page.clone();
        let histogram = page.histogram().unwrap();
        assert_eq!(histogram.depth, 16);
        assert_eq!(histogram.pixels, 65_536);
        for channel in [
            histogram.luma,
            histogram.red,
            histogram.green,
            histogram.blue,
        ] {
            assert_eq!(channel.bins().len(), 65_536);
            assert!(channel.bins().iter().all(|count| *count == 1));
            assert_eq!(channel.columns(), &[256; 256]);
            assert_eq!(channel.mean(), 32767.5);
            assert_eq!(channel.median(), 32767);
        }
        assert!(page.same_view(&before));
    }

    #[test]
    fn translucent_high_depth_pixels_do_not_expose_hidden_color() {
        let image = ImageBuffer::from_pixel(1, 1, Rgba([7_u16, 48001, 1337, 0]));
        let histogram = Page::from_image(image.into(), "Film".into())
            .unwrap()
            .histogram()
            .unwrap();
        assert_eq!(histogram.depth, 16);
        assert_eq!(histogram.luma.bins()[65535], 1);
        assert_eq!(histogram.green.bins()[48001], 0);
    }
}
