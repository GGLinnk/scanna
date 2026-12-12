use std::io::{Seek, Write};

use ::tiff::{
    TiffError,
    encoder::{
        Compression, DeflateLevel, Rational, TiffEncoder, TiffKind, TiffKindBig, TiffKindStandard,
        TiffValue, colortype,
    },
    tags::{ExtraSamples, PhotometricInterpretation, ResolutionUnit, Tag},
};
use image::{DynamicImage, GenericImageView};

use crate::document::{DocumentError, Page};

pub(super) fn write(pages: &[Page], writer: impl Write + Seek) -> Result<(), DocumentError> {
    if needs_big_tiff(pages) {
        encode::<_, TiffKindBig>(pages, writer)
    } else {
        encode::<_, TiffKindStandard>(pages, writer)
    }
}

// Choose the offset width before writing the header. Reserve space for
// incompressible Deflate strips, strip tables and each image directory.
fn needs_big_tiff(pages: &[Page]) -> bool {
    const DIRECTORY_ALLOWANCE: u64 = 32 * 1024;
    let mut size = 8u64;
    for page in pages {
        let [width, height] = page.dimensions();
        let stride = match page.color {
            image::ColorType::La8 => 4,
            image::ColorType::La16 => 8,
            color => u64::from(color.bytes_per_pixel()),
        };
        let raw = (u64::from(width) * u64::from(height)).saturating_mul(stride);
        // Each UTF-8 byte in a group name can expand to a percent escape.
        const ESCAPE_BYTES: u64 = 3;
        let group = page.tiff_group().map_or(0, |name| name.len() as u64);
        size = size
            .saturating_add(group.saturating_mul(ESCAPE_BYTES))
            .saturating_add(raw)
            .saturating_add(raw.div_ceil(100))
            .saturating_add(DIRECTORY_ALLOWANCE);
        if size > u64::from(u32::MAX) {
            return true;
        }
    }
    false
}

fn encode<W: Write + Seek, K: TiffKind>(pages: &[Page], writer: W) -> Result<(), DocumentError> {
    let mut encoder = TiffEncoder::<W, K>::new_generic(writer)
        .map_err(DocumentError::EncodeTiff)?
        .with_compression(Compression::Deflate(DeflateLevel::Balanced));
    for page in pages {
        let pixels = page.render()?;
        let size = pixels.dimensions();
        match pixels {
            DynamicImage::ImageLuma8(image) => {
                plane::<colortype::Gray8, _, K>(&mut encoder, size, page, image.as_raw())
            }
            DynamicImage::ImageLuma16(image) => {
                plane::<colortype::Gray16, _, K>(&mut encoder, size, page, image.as_raw())
            }
            DynamicImage::ImageRgb8(image) => {
                plane::<colortype::RGB8, _, K>(&mut encoder, size, page, image.as_raw())
            }
            DynamicImage::ImageRgb16(image) => {
                plane::<colortype::RGB16, _, K>(&mut encoder, size, page, image.as_raw())
            }
            DynamicImage::ImageRgba16(image) => {
                plane::<colortype::RGBA16, _, K>(&mut encoder, size, page, image.as_raw())
            }
            DynamicImage::ImageLumaA16(_) => plane::<colortype::RGBA16, _, K>(
                &mut encoder,
                size,
                page,
                pixels.into_rgba16().as_raw(),
            ),
            DynamicImage::ImageRgb32F(image) => {
                plane::<colortype::RGB32Float, _, K>(&mut encoder, size, page, image.as_raw())
            }
            DynamicImage::ImageRgba32F(image) => {
                plane::<colortype::RGBA32Float, _, K>(&mut encoder, size, page, image.as_raw())
            }
            other => plane::<colortype::RGBA8, _, K>(
                &mut encoder,
                size,
                page,
                other.into_rgba8().as_raw(),
            ),
        }
        .map_err(DocumentError::EncodeTiff)?;
    }
    Ok(())
}

fn plane<C: colortype::ColorType, W: Write + Seek, K: TiffKind>(
    encoder: &mut TiffEncoder<W, K>,
    (width, height): (u32, u32),
    page: &Page,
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
    if let Some(description) = page.tiff_description()? {
        image
            .encoder()
            .write_tag(Tag::ImageDescription, description.as_str())?;
    }
    if let Some(name) = page.tiff_side_name() {
        image
            .encoder()
            .write_tag(crate::document::page::PAGE_NAME, name)?;
    }
    if let Some([x, y]) = page.dpi() {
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
    use crate::document::{ExportFormat, ImportBatch, Page, SheetSide};
    use image::{DynamicImage, Rgb, RgbImage};

    #[test]
    fn large_batches_choose_wide_offsets_without_allocating_the_full_series() {
        let page = Page::from_image(DynamicImage::new_rgb8(1024, 1024), "Page".into()).unwrap();
        assert!(!super::needs_big_tiff(&vec![page.clone(); 100]));
        assert!(super::needs_big_tiff(&vec![page.clone(); 1400]));
        let cropped = page.cropped_pixels([0, 0, 128, 128]).unwrap();
        assert!(!super::needs_big_tiff(&vec![cropped; 1400]));
    }

    #[test]
    fn big_tiff_round_trip_keeps_two_pages_and_their_resolutions() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("wide.tiff");
        let mut first = Page::from_image(DynamicImage::new_luma16(12, 9), "Cover".into()).unwrap();
        first.set_dpi(Some([300., 200.]));
        let mut second = first.clone();
        first.set_sheet_side(SheetSide::Front);
        second.set_sheet_side(SheetSide::Back);
        second.set_group("Archives");
        second.include_group_in_tiff(true);
        second.rotate(true);
        super::encode::<_, super::TiffKindBig>(
            &[first, second],
            std::fs::File::create(&path).unwrap(),
        )
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(matches!(&bytes[..4], b"II+\0" | b"MM\0+"));
        let batch = ImportBatch::from_paths(vec![path]);
        assert!(batch.failures.is_empty(), "{:?}", batch.failures);
        assert_eq!(batch.pages.len(), 2);
        assert_eq!(batch.pages[0].sheet_side(), Some(SheetSide::Front));
        assert_eq!(batch.pages[1].sheet_side(), Some(SheetSide::Back));
        assert_eq!(batch.pages[0].group(), None);
        assert_eq!(batch.pages[1].group(), Some("Archives"));
        assert_eq!(batch.pages[1].tiff_group(), None);
        assert_eq!(batch.pages[0].dimensions(), [12, 9]);
        assert_eq!(batch.pages[0].dpi(), Some([300., 200.]));
        assert_eq!(batch.pages[1].dimensions(), [9, 12]);
        assert_eq!(batch.pages[1].dpi(), Some([200., 300.]));
    }

    #[test]
    fn only_known_names_restore_sides_and_a_false_blank_claim_cannot_hide_ink() {
        for (name, expected) in [
            ("Scanna duplex blank back", Some(SheetSide::Back)),
            ("Scanna duplex blank test", None),
            ("An unrelated page name", None),
        ] {
            let mut data = std::io::Cursor::new(Vec::new());
            let mut encoder = super::TiffEncoder::new(&mut data).unwrap();
            let mut image = encoder.new_image::<super::colortype::Gray8>(8, 8).unwrap();
            image
                .encoder()
                .write_tag(crate::document::page::PAGE_NAME, name)
                .unwrap();
            image.write_data(&[0_u8; 64]).unwrap();
            let page = Page::from_encoded(data.get_ref(), "Source".into()).unwrap();
            assert_eq!(page.sheet_side(), expected);
            assert!(!page.source_is_blank());
        }
    }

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
