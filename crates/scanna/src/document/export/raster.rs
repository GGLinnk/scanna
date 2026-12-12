//! Lossless still-image output and physical pixel densities.

use crate::DocumentError;
use image::{ColorType, DynamicImage};
use std::io::Write;
use zune_core::{bit_depth::BitDepth, colorspace::ColorSpace, options::EncoderOptions};

/// Normalizes floating-point rasters to the largest supported integer sample width.
fn integer(image: DynamicImage) -> DynamicImage {
    match image.color() {
        ColorType::Rgb32F => DynamicImage::ImageRgb16(image.into_rgb16()),
        ColorType::Rgba32F => DynamicImage::ImageRgba16(image.into_rgba16()),
        _ => image,
    }
}

pub(super) fn jxl(image: DynamicImage, mut writer: impl Write) -> Result<(), DocumentError> {
    let image = integer(image);
    let color = match image.color() {
        ColorType::L8 | ColorType::L16 => ColorSpace::Luma,
        ColorType::La8 | ColorType::La16 => ColorSpace::LumaA,
        ColorType::Rgb8 | ColorType::Rgb16 => ColorSpace::RGB,
        _ => ColorSpace::RGBA,
    };
    let depth = if image.color().bits_per_pixel() > 8 * u16::from(image.color().channel_count()) {
        BitDepth::Sixteen
    } else {
        BitDepth::Eight
    };
    let options = EncoderOptions::new(
        image.width() as usize,
        image.height() as usize,
        color,
        depth,
    );
    let mut buffer = Vec::new();
    zune_jpegxl::JxlSimpleEncoder::new(image.as_bytes(), options).encode(&mut buffer)?;
    writer.write_all(&buffer).map_err(DocumentError::Write)
}

pub(super) fn png(
    image: DynamicImage,
    dpi: Option<[f32; 2]>,
    writer: impl Write,
) -> Result<(), DocumentError> {
    let image = integer(image);
    let mut encoder = png::Encoder::new(writer, image.width(), image.height());
    let color = match image.color() {
        ColorType::L8 | ColorType::L16 => png::ColorType::Grayscale,
        ColorType::La8 | ColorType::La16 => png::ColorType::GrayscaleAlpha,
        ColorType::Rgb8 | ColorType::Rgb16 => png::ColorType::Rgb,
        _ => png::ColorType::Rgba,
    };
    encoder.set_color(color);
    let wide = image.color().bits_per_pixel() > 8 * u16::from(image.color().channel_count());
    encoder.set_depth(if wide {
        png::BitDepth::Sixteen
    } else {
        png::BitDepth::Eight
    });
    const METERS_PER_INCH: f32 = 0.0254;
    encoder.set_pixel_dims(dpi.map(|[x, y]| png::PixelDimensions {
        xppu: (x / METERS_PER_INCH).round() as u32,
        yppu: (y / METERS_PER_INCH).round() as u32,
        unit: png::Unit::Meter,
    }));
    let mut output = encoder.write_header()?;
    if wide && cfg!(target_endian = "little") {
        let mut bytes = image.into_bytes();
        for pair in bytes.as_chunks_mut::<2>().0 {
            pair.swap(0, 1);
        }
        output.write_image_data(&bytes)?;
    } else {
        output.write_image_data(image.as_bytes())?;
    }
    output.finish()?;
    Ok(())
}
