use image::{DynamicImage, Rgb, RgbImage};
use serde::{Deserialize, Serialize};

use super::{Tone, geometry};
use crate::document::{DocumentError, Page, over_white};

const INK_THRESHOLD: u8 = 225;
const MIN_INK_PER_MILLION: u64 = 100;
const SHARPEN_SIGMA: f32 = 1.2;
const SHARPEN_THRESHOLD: i32 = 8;
const WHITE_PERCENTILE: usize = 100;

/// Reproducible corrections applied to the visible crop in reading orientation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cleanup {
    /// Final color treatment.
    pub tone: Tone,
    /// Signed offset in eight-bit channel units.
    pub brightness: i16,
    /// Contrast adjustment in percent.
    pub contrast: i16,
    /// Reflect left and right before deskew.
    pub mirror: bool,
    /// Reflect top and bottom before deskew.
    pub flip: bool,
    /// Normalize the bright end of each color channel independently.
    pub white_balance: bool,
    /// Estimate small text line inclinations and expand the canvas to retain corners.
    pub deskew: bool,
    /// Trim white margins after straightening.
    pub trim: bool,
    /// Increase local contrast at edges.
    pub sharpen: bool,
    /// Reject near-white pages before enhancements.
    pub skip_blank: bool,
}

impl Cleanup {
    /// Largest absolute brightness adjustment.
    pub const MAX_BRIGHTNESS: i16 = 255;
    /// Largest absolute contrast adjustment.
    pub const MAX_CONTRAST: i16 = 100;

    /// Checks profile values before decoding a page.
    pub fn valid(&self) -> bool {
        (-Self::MAX_BRIGHTNESS..=Self::MAX_BRIGHTNESS).contains(&self.brightness)
            && (-Self::MAX_CONTRAST..=Self::MAX_CONTRAST).contains(&self.contrast)
    }

    /// Returns an edited snapshot, or no page when blank removal is enabled and matches.
    ///
    /// # Errors
    ///
    /// Invalid adjustments, inaccessible source files and encoding failures leave the original intact.
    pub fn apply(&self, page: &Page) -> Result<Option<Page>, DocumentError> {
        if !self.valid() {
            return Err(DocumentError::InvalidProcessing);
        }
        if *self == Self::default() {
            return Ok(Some(page.clone()));
        }
        let mut image = flatten(page.render()?);
        if self.skip_blank && Self::is_blank(&image) {
            return Ok(None);
        }
        if self.white_balance {
            balance(&mut image);
        }
        let mut image = DynamicImage::ImageRgb8(image);
        if self.mirror {
            image = image.fliph();
        }
        if self.flip {
            image = image.flipv();
        }
        if self.deskew {
            image = geometry::deskew(image);
        }
        if self.brightness != 0 {
            image = image.brighten(self.brightness.into());
        }
        if self.contrast != 0 {
            image = image.adjust_contrast(self.contrast.into());
        }
        if self.sharpen {
            image = image.unsharpen(SHARPEN_SIGMA, SHARPEN_THRESHOLD);
        }
        image = self.tone.apply(image);
        if self.trim {
            image = geometry::trim(image);
        }
        let mut result = Page::from_image(image, page.name().to_owned())?;
        result.set_dpi(page.dpi());
        result.set_paper_format(page.paper_format());
        result.series.clone_from(&page.series);
        result.set_group(page.group().unwrap_or_default());
        Ok(Some(result))
    }

    /// Treats a page with less than 0.01 percent dark pixels as blank.
    pub fn is_blank(image: &RgbImage) -> bool {
        const MILLION: u64 = 1_000_000;
        let threshold =
            (u64::from(image.width()) * u64::from(image.height()) * MIN_INK_PER_MILLION)
                .div_ceil(MILLION);
        image
            .pixels()
            .filter(|p| p.0.iter().any(|&v| v < INK_THRESHOLD))
            .take(threshold as usize)
            .count()
            < threshold as usize
    }
}

pub(in crate::document) fn flatten(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let rgba = image.into_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        Rgb(over_white(rgba.get_pixel(x, y).0))
    })
}

fn balance(image: &mut RgbImage) {
    const LEVELS: usize = u8::MAX as usize + 1;
    let mut bins = [[0_usize; LEVELS]; 3];
    for pixel in image.pixels() {
        for (channel, histogram) in pixel.0.into_iter().zip(&mut bins) {
            histogram[channel as usize] += 1;
        }
    }
    let discard = image.pixels().len() / WHITE_PERCENTILE;
    let whites = bins.map(|histogram| {
        let mut count = 0;
        (1..=u8::MAX)
            .rev()
            .find(|&v| {
                count += histogram[v as usize];
                count > discard
            })
            .unwrap_or(u8::MAX)
    });
    for pixel in image.pixels_mut() {
        for (channel, white) in pixel.0.iter_mut().zip(whites) {
            *channel =
                (u16::from((*channel).min(white)) * u16::from(u8::MAX) / u16::from(white)) as u8;
        }
    }
}
