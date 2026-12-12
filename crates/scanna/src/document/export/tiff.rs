use std::io::{Seek, Write};

use ::tiff::{
    TiffError,
    encoder::{Compression, DeflateLevel, Rational, TiffEncoder, TiffValue, colortype},
    tags::{ExtraSamples, PhotometricInterpretation, ResolutionUnit, Tag},
};
use image::{DynamicImage, GenericImageView};

use crate::document::{DocumentError, Page};

pub(super) fn write(pages: &[Page], writer: impl Write + Seek) -> Result<(), DocumentError> {
    let mut encoder = TiffEncoder::new(writer)
        .map_err(DocumentError::EncodeTiff)?
        .with_compression(Compression::Deflate(DeflateLevel::Balanced));
    for page in pages {
        let pixels = page.render()?;
        let size = pixels.dimensions();
        let dpi = page.dpi();
        match pixels {
            DynamicImage::ImageLuma8(image) => {
                plane::<colortype::Gray8, _>(&mut encoder, size, dpi, image.as_raw())
            }
            DynamicImage::ImageLuma16(image) => {
                plane::<colortype::Gray16, _>(&mut encoder, size, dpi, image.as_raw())
            }
            DynamicImage::ImageRgb8(image) => {
                plane::<colortype::RGB8, _>(&mut encoder, size, dpi, image.as_raw())
            }
            DynamicImage::ImageRgb16(image) => {
                plane::<colortype::RGB16, _>(&mut encoder, size, dpi, image.as_raw())
            }
            DynamicImage::ImageRgba16(image) => {
                plane::<colortype::RGBA16, _>(&mut encoder, size, dpi, image.as_raw())
            }
            DynamicImage::ImageLumaA16(_) => plane::<colortype::RGBA16, _>(
                &mut encoder,
                size,
                dpi,
                pixels.into_rgba16().as_raw(),
            ),
            DynamicImage::ImageRgb32F(image) => {
                plane::<colortype::RGB32Float, _>(&mut encoder, size, dpi, image.as_raw())
            }
            DynamicImage::ImageRgba32F(image) => {
                plane::<colortype::RGBA32Float, _>(&mut encoder, size, dpi, image.as_raw())
            }
            other => {
                plane::<colortype::RGBA8, _>(&mut encoder, size, dpi, other.into_rgba8().as_raw())
            }
        }
        .map_err(DocumentError::EncodeTiff)?;
    }
    Ok(())
}

fn plane<C: colortype::ColorType, W: Write + Seek>(
    encoder: &mut TiffEncoder<W>,
    (width, height): (u32, u32),
    dpi: Option<[f32; 2]>,
    data: &[C::Inner],
) -> Result<(), TiffError>
where
    [C::Inner]: TiffValue,
{
    let mut image = encoder.new_image::<C>(width, height)?;
    if C::TIFF_VALUE == PhotometricInterpretation::RGB && C::BITS_PER_SAMPLE.len() == 4 {
        let alpha = [ExtraSamples::UnassociatedAlpha.to_u16()];
        image.encoder().write_tag(Tag::ExtraSamples, &alpha[..])?;
    }
    if let Some([x, y]) = dpi {
        let rational = |v: f32| Rational {
            n: (v * 100.0).round().max(1.0) as u32,
            d: 100,
        };
        let ifd = image.encoder();
        ifd.write_tag(Tag::ResolutionUnit, ResolutionUnit::Inch.to_u16())?;
        ifd.write_tag(Tag::XResolution, rational(x))?;
        ifd.write_tag(Tag::YResolution, rational(y))?;
    }
    image.write_data(data)
}

#[cfg(test)]
mod tests {
    use crate::document::{ExportFormat, ImportBatch, Page};
    use image::{DynamicImage, Rgb, RgbImage};

    #[test]
    fn multipage_tiff_round_trip_keeps_order_and_edited_pixels() {
        let make_page = |name: &str, width, color| {
            let image = RgbImage::from_pixel(width, 4, Rgb(color));
            Page::from_image(DynamicImage::ImageRgb8(image), name.into()).unwrap()
        };
        let mut first = make_page("red", 8, [220, 10, 20]);
        first.set_crop([0.25, 0.0, 0.75, 1.0]);
        let second = make_page("blue", 6, [10, 20, 220]);
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("series.tiff");
        ExportFormat::Tiff.write(&[first, second], &file).unwrap();
        let imported = ImportBatch::from_paths(vec![file]);
        assert!(imported.failures.is_empty());
        assert_eq!(imported.pages.len(), 2);
        for (page, width, color) in [
            (&imported.pages[0], 4, [220, 10, 20]),
            (&imported.pages[1], 6, [10, 20, 220]),
        ] {
            let pixels = page.render().unwrap().to_rgb8();
            assert_eq!(pixels.dimensions(), (width, 4));
            assert_eq!(pixels.get_pixel(0, 0).0, color);
        }
    }
}
