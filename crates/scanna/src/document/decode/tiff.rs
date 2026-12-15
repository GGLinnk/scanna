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

pub(super) fn visit<B, E: From<DocumentError>>(
    mut decoder: Decoder<impl Read + Seek>,
    name: &str,
    check: impl Fn(super::ImageSize) -> Result<(), E>,
    mut visit: impl FnMut(Page) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, E> {
    let mut number = 1;
    loop {
        let (width, height) = decoder.dimensions().map_err(DocumentError::from)?;
        let color = decoder.colortype().map_err(DocumentError::from)?;
        check(super::ImageSize::Decoded {
            dimensions: [width, height],
            bytes: decoded_bytes(width, height, color)?,
        })?;
        let orientation = decoder
            .find_tag_unsigned::<u8>(Tag::Orientation)
            .map_err(DocumentError::from)?;
        let dpi = super::density::tiff(&mut decoder);
        let metadata = super::TiffMetadata::read(&mut decoder);
        let pixels = decoder.read_image().map_err(DocumentError::from)?;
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
        decoder.next_image().map_err(DocumentError::from)?;
        number += 1;
    }
}

// The TIFF decoder leaves sub-byte grayscale packed. The stored page expands it.
fn decoded_bytes(width: u32, height: u32, color: ColorType) -> Result<u64, DocumentError> {
    use ColorType::{Gray, GrayA, RGB, RGBA};
    let output = match color {
        Gray(1 | 2 | 4 | 8) => image::ColorType::L8,
        GrayA(8) => image::ColorType::La8,
        RGB(8) => image::ColorType::Rgb8,
        RGBA(8) => image::ColorType::Rgba8,
        Gray(16) => image::ColorType::L16,
        GrayA(16) => image::ColorType::La16,
        RGB(16) => image::ColorType::Rgb16,
        RGBA(16) => image::ColorType::Rgba16,
        _ => return Err(DocumentError::TiffColor(color)),
    };
    Ok(super::raster_bytes([width, height], output))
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

#[cfg(test)]
mod tests {
    use super::{ColorType, decoded_bytes};

    #[test]
    fn the_directory_check_uses_expanded_gray_and_all_color_channels() {
        for depth in [1, 2, 4, 8] {
            assert_eq!(decoded_bytes(9, 3, ColorType::Gray(depth)).unwrap(), 27);
        }
        assert_eq!(decoded_bytes(9, 3, ColorType::GrayA(16)).unwrap(), 108);
        assert_eq!(decoded_bytes(9, 3, ColorType::RGB(16)).unwrap(), 162);
        assert_eq!(decoded_bytes(9, 3, ColorType::RGBA(8)).unwrap(), 108);
        assert_eq!(
            decoded_bytes(u32::MAX, u32::MAX, ColorType::RGBA(16)).unwrap(),
            u64::MAX
        );
    }
}
