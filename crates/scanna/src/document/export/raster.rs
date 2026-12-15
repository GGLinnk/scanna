//! Still-image output and physical pixel densities.

use crate::{DocumentError, ExportSettings};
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

pub(super) fn jxl(
    image: DynamicImage,
    quality: Option<u8>,
    mut writer: impl Write,
) -> Result<(), DocumentError> {
    let image = integer(image);
    let level = quality.unwrap_or(ExportSettings::LOSSLESS_JPEG_XL_QUALITY);
    // zune-jpegxl 0.5.3 reads both La16 samples as signed values above 32767.
    let bytes =
        if level == ExportSettings::LOSSLESS_JPEG_XL_QUALITY && image.color() != ColorType::La16 {
            lossless_jxl(&image)?
        } else {
            encode_jxl_at_quality(image, level)?
        };
    writer.write_all(&bytes).map_err(DocumentError::Write)
}

fn encode_jxl_at_quality(image: DynamicImage, quality: u8) -> Result<Vec<u8>, DocumentError> {
    use oxideav_jpegxl::{EncodeOptions, JxlImage, JxlPixelFormat as Format};

    let format = match image.color() {
        ColorType::L8 => Format::Gray8,
        ColorType::La8 => Format::Ya8,
        ColorType::Rgb8 => Format::Rgb24,
        ColorType::Rgba8 => Format::Rgba,
        ColorType::L16 => Format::Gray16Le,
        ColorType::La16 => Format::Ya16Le,
        ColorType::Rgb16 => Format::Rgb48Le,
        ColorType::Rgba16 => Format::Rgba64Le,
        other => return Err(DocumentError::JxlColor(other)),
    };
    let (width, height) = (image.width(), image.height());
    let mut bytes = image.into_bytes();
    if cfg!(target_endian = "big") && format.bytes_per_sample() > 1 {
        swap_samples(&mut bytes);
    }
    let frame = JxlImage::packed(width, height, format, bytes)?;
    // Use lossless Modular at 100. Below 100, only VarDCT keeps alpha exact.
    let options = EncodeOptions::new()
        .with_quality(quality)
        .with_modular(false)
        .with_patches(false);
    Ok(oxideav_jpegxl::encode(&frame, &options)?)
}

fn lossless_jxl(image: &DynamicImage) -> Result<Vec<u8>, DocumentError> {
    let color = match image.color() {
        ColorType::L8 | ColorType::L16 => ColorSpace::Luma,
        ColorType::La8 => ColorSpace::LumaA,
        ColorType::Rgb8 | ColorType::Rgb16 => ColorSpace::RGB,
        ColorType::Rgba8 | ColorType::Rgba16 => ColorSpace::RGBA,
        other => return Err(DocumentError::JxlColor(other)),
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
    Ok(buffer)
}

fn swap_samples(bytes: &mut [u8]) {
    const SAMPLE_BYTES: usize = size_of::<u16>();
    for pair in bytes.as_chunks_mut::<SAMPLE_BYTES>().0 {
        pair.reverse();
    }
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
        swap_samples(&mut bytes);
        output.write_image_data(&bytes)?;
    } else {
        output.write_image_data(image.as_bytes())?;
    }
    output.finish()?;
    Ok(())
}
