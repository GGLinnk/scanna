use std::{
    io::{Read, Seek},
    ops::ControlFlow,
};

use image::{DynamicImage, ImageBuffer, Pixel, metadata::Orientation};
use tiff::{
    ColorType,
    decoder::{Decoder, DecodingResult},
    tags::Tag,
};

use crate::document::{DocumentError, Page};

pub(super) fn visit<B>(
    mut decoder: Decoder<impl Read + Seek>,
    name: &str,
    mut visit: impl FnMut(Page) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, DocumentError> {
    let mut number = 1;
    loop {
        let (width, height) = decoder.dimensions()?;
        let color = decoder.colortype()?;
        let orientation = decoder.find_tag_unsigned::<u8>(Tag::Orientation)?;
        let dpi = super::density::tiff(&mut decoder);
        let metadata = super::TiffMetadata::read(&mut decoder);
        let pixels = decoder.read_image()?;
        let mut image = from_pixels(width, height, color, pixels)?;
        let orientation = orientation
            .and_then(Orientation::from_exif)
            .unwrap_or(Orientation::NoTransforms);
        image.apply_orientation(orientation);
        let mut page = Page::from_image(image, format!("{name} [{number}]"))?;
        page.set_dpi(super::density::oriented(dpi, orientation));
        metadata.apply(&mut page);
        let step = visit(page);
        if step.is_break() || !decoder.more_images() {
            return Ok(step);
        }
        decoder.next_image()?;
        number += 1;
    }
}

fn from_pixels(
    width: u32,
    height: u32,
    color: ColorType,
    pixels: DecodingResult,
) -> Result<DynamicImage, DocumentError> {
    use ColorType::{Gray, GrayA, RGB, RGBA};
    use DecodingResult::{U8, U16};
    use DynamicImage::*;

    match (color, pixels) {
        (Gray(bits @ (1 | 2 | 4)), U8(data)) => {
            let row_bytes = (width as usize * usize::from(bits)).div_ceil(u8::BITS as usize);
            if data.len() != row_bytes * height as usize {
                return Err(DocumentError::TiffDimensions);
            }
            let mask = (1 << bits) - 1;
            let image = ImageBuffer::from_fn(width, height, |x, y| {
                let bit = x as usize * usize::from(bits);
                let byte = data[y as usize * row_bytes + bit / u8::BITS as usize];
                let shift = u8::BITS as usize - usize::from(bits) - bit % u8::BITS as usize;
                let sample = (byte >> shift) & mask;
                image::Luma([sample * (u8::MAX / mask)])
            });
            Ok(ImageLuma8(image))
        }
        (Gray(8), U8(data)) => buffer(width, height, data, ImageLuma8),
        (GrayA(8), U8(data)) => buffer(width, height, data, ImageLumaA8),
        (RGB(8), U8(data)) => buffer(width, height, data, ImageRgb8),
        (RGBA(8), U8(data)) => buffer(width, height, data, ImageRgba8),
        (Gray(16), U16(data)) => buffer(width, height, data, ImageLuma16),
        (GrayA(16), U16(data)) => buffer(width, height, data, ImageLumaA16),
        (RGB(16), U16(data)) => buffer(width, height, data, ImageRgb16),
        (RGBA(16), U16(data)) => buffer(width, height, data, ImageRgba16),
        _ => Err(DocumentError::TiffColor(color)),
    }
}

fn buffer<P: Pixel>(
    width: u32,
    height: u32,
    data: Vec<P::Subpixel>,
    wrap: impl FnOnce(ImageBuffer<P, Vec<P::Subpixel>>) -> DynamicImage,
) -> Result<DynamicImage, DocumentError> {
    ImageBuffer::from_raw(width, height, data)
        .map(wrap)
        .ok_or(DocumentError::TiffDimensions)
}
