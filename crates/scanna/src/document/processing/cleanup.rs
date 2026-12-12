use image::{DynamicImage, Rgb, RgbImage};
use serde::{Deserialize, Serialize};

use super::{Film, Levels, Reduction, Tone, geometry};
use crate::document::{DocumentError, Page, Recognition, over_white};

const INK_THRESHOLD: u8 = 225;
const MIN_INK_PER_MILLION: u64 = 100;
const SHARPEN_SIGMA: f32 = 1.2;
const SHARPEN_THRESHOLD: i32 = 8;
const WHITE_PERCENTILE: usize = 100;

/// Reproducible corrections applied to the visible crop in reading orientation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cleanup {
    /// Pixel origin and size within each framed page before enhancements.
    pub pixel_crop: Option<[u32; 4]>,
    /// Proportional output bounds after trimming and before automatic orientation.
    pub resize: super::Resize,
    /// Optional edge strength from one through five when sharpening is enabled.
    pub sharpness: Option<u8>,
    /// Optional scanner color correction applied before final toning and text recognition.
    pub color_profile: Option<super::ColorProfile>,
    /// Final color treatment.
    pub tone: Tone,
    /// Per-channel levels and curves.
    pub levels: Levels,
    /// Photographic original response.
    pub film: Film,
    /// Suppress grain while retaining local contrast.
    pub grain: Reduction,
    /// Repair isolated outlier pixels using the visible RGB channels.
    pub dust: Reduction,
    /// Printed halftone screen frequency, in lines per inch.
    pub descreen_dpi: Option<u16>,
    /// Manual clockwise adjustment in tenths of a degree.
    pub angle_tenths: i16,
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
    /// Use printed text to orient a page unless the user already rotated it.
    pub auto_orient: bool,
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
        self.levels.valid()
            && self.resize.valid()
            && self.sharpness.is_none_or(|v| (1..=5).contains(&v))
            && self.pixel_crop.is_none_or(|[x, y, w, h]| {
                w > 0 && h > 0 && x.checked_add(w).is_some() && y.checked_add(h).is_some()
            })
            && (-450..=450).contains(&self.angle_tenths)
            && self
                .descreen_dpi
                .is_none_or(|dpi| (25..=300).contains(&dpi))
            && (-Self::MAX_BRIGHTNESS..=Self::MAX_BRIGHTNESS).contains(&self.brightness)
            && (-Self::MAX_CONTRAST..=Self::MAX_CONTRAST).contains(&self.contrast)
    }

    /// Returns an edited snapshot, or no page when blank removal is enabled and matches.
    ///
    /// # Errors
    ///
    /// Invalid adjustments, inaccessible source files and encoding failures leave the original intact.
    pub fn apply(&self, page: &Page) -> Result<Option<Page>, DocumentError> {
        self.prepare()?(page)
    }

    /// Shares one recognition engine across an ordered batch.
    ///
    /// # Errors
    ///
    /// Rejects invalid settings or incompatible OCR models before processing any pages.
    pub fn prepare(
        &self,
    ) -> Result<impl Fn(&Page) -> Result<Option<Page>, DocumentError> + '_, DocumentError> {
        self.prepare_with(&Recognition::default())
    }

    /// Uses the selected text engine for automatic orientation.
    ///
    /// # Errors
    ///
    /// Rejects invalid processing settings or an unusable recognizer.
    pub fn prepare_with(
        &self,
        recognition: &Recognition,
    ) -> Result<impl Fn(&Page) -> Result<Option<Page>, DocumentError> + use<'_>, DocumentError>
    {
        if !self.valid() {
            return Err(DocumentError::InvalidProcessing);
        }
        let engine = self.auto_orient.then(|| recognition.engine()).transpose()?;
        Ok(move |page: &Page| {
            let Some(mut output) = self.apply_pixels(page)? else {
                return Ok(None);
            };
            if let Some(engine) = &engine
                && !page.rotation_locked
            {
                let layer = engine.read(&output)?;
                if layer
                    .lines
                    .iter()
                    .flatten()
                    .filter(|word| word.text.chars().any(|c| c.is_alphabetic()))
                    .count()
                    >= 2
                {
                    for _ in 0..layer.turns {
                        output.rotate(true);
                    }
                }
            }
            Ok(Some(output))
        })
    }

    pub(crate) fn preserves_pixels(&self) -> bool {
        *self
            == Self {
                auto_orient: self.auto_orient,
                pixel_crop: self.pixel_crop,
                sharpness: self.sharpness,
                skip_blank: self.skip_blank,
                ..Self::default()
            }
    }

    pub(crate) fn apply_pixels(&self, page: &Page) -> Result<Option<Page>, DocumentError> {
        let view = self
            .pixel_crop
            .map(|bounds| page.cropped_pixels(bounds))
            .transpose()?;
        let page = view.as_ref().unwrap_or(page);
        let no_enhancement = self.preserves_pixels();
        if no_enhancement && !self.skip_blank {
            return Ok(Some(page.clone()));
        }
        let mut image = flatten(page.render()?);
        if self.skip_blank && Self::is_blank(&image) {
            return Ok(None);
        }
        if no_enhancement {
            return Ok(Some(page.clone()));
        }
        if let Some(screen) = self.descreen_dpi {
            let dpi = page.dpi().map_or(300., |axes| axes[0]);
            let sigma = (dpi / f32::from(screen) * 0.35).clamp(0.5, 3.);
            image = image::imageops::blur(&image, sigma);
        }
        Reduction::filter(&mut image, self.grain, self.dust);
        self.film.apply(&mut image);
        if self.white_balance {
            balance(&mut image);
        }
        self.levels.apply(&mut image);
        if let Some(profile) = &self.color_profile {
            for pixel in image.pixels_mut() {
                pixel.0 = profile.correct(pixel.0);
            }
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
        if self.angle_tenths != 0 {
            image = geometry::rotate(image, f32::from(self.angle_tenths) / 10.);
        }
        if self.brightness != 0 {
            image = image.brighten(self.brightness.into());
        }
        if self.contrast != 0 {
            image = image.adjust_contrast(self.contrast.into());
        }
        if self.sharpen {
            let strength = self.sharpness.unwrap_or(1);
            image = image.unsharpen(
                SHARPEN_SIGMA * f32::from(strength),
                SHARPEN_THRESHOLD / i32::from(strength),
            );
        }
        image = self.tone.apply(image);
        if self.trim {
            image = geometry::trim(image);
        }
        let mut dpi = page.dpi();
        let image = self.resize.apply(image, &mut dpi)?;
        let mut result = Page::from_image(image, page.name().to_owned())?;
        result.set_dpi(dpi);
        result.set_paper_format(page.paper_format());
        result.series.clone_from(&page.series);
        result.rotation_locked = page.rotation_locked;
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

pub(crate) fn flatten(image: DynamicImage) -> RgbImage {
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
