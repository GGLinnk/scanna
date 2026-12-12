//! Check PDF image samples independently of page rendering and display depth.

use std::io::Read;

use flate2::read::ZlibDecoder;
use image::{DynamicImage, GrayImage, ImageBuffer, Luma, LumaA, Rgb, RgbImage, Rgba};
use lopdf::{Document, LoadOptions};
use scanna::{ExportFormat, ExportSettings, OcrProvider, Page};

fn page(image: impl Into<DynamicImage>) -> Page {
    Page::from_image(image.into(), "Scan".into()).unwrap()
}

fn export(pages: &[Page], jpeg_quality: Option<u8>) -> Document {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scan.pdf");
    let settings = ExportSettings {
        jpeg_quality,
        ..Default::default()
    };
    ExportFormat::Pdf
        .write_with(pages, &path, &settings, false, None)
        .unwrap();
    Document::load(path).unwrap()
}

fn samples(pdf: &Document, number: u32, space: &str, depth: i64, dimensions: [i64; 2]) -> Vec<u8> {
    let images = pdf.get_page_images(pdf.get_pages()[&number]).unwrap();
    assert_eq!(images.len(), 1);
    let image = &images[0];
    assert_eq!(image.color_space.as_deref(), Some(space));
    assert_eq!(image.bits_per_component, Some(depth));
    assert_eq!([image.width, image.height], dimensions);
    assert_eq!(image.filters.as_ref().unwrap(), &["FlateDecode"]);
    let mut buffer = Vec::new();
    ZlibDecoder::new(image.content)
        .read_to_end(&mut buffer)
        .unwrap();
    buffer
}

#[test]
fn binary_rows_start_at_the_high_bit_even_with_padding() {
    for width in [1, 7, 8, 9, 17] {
        let gray = GrayImage::from_fn(width, 3, |x, y| {
            Luma([if (x == 0 || x == width - 1) == (y != 1) {
                255
            } else {
                0
            }])
        });
        let pdf = export(&[page(gray.clone())], None);
        let packed = samples(&pdf, 1, "DeviceGray", 1, [width.into(), 3]);
        let stride = width.div_ceil(8) as usize;
        assert_eq!(packed.len(), stride * 3);
        for (y, row) in packed.chunks_exact(stride).enumerate() {
            for x in 0..stride * 8 {
                let white = row[x / 8] & (0x80 >> (x % 8)) != 0;
                let visible = x < width as usize && gray[(x as u32, y as u32)][0] == 255;
                assert_eq!(white, visible, "width {width}, x {x}, y {y}");
            }
        }
    }
}

#[test]
fn mixed_pages_keep_all_levels_and_visible_neutral_pixels() {
    let gamma = GrayImage::from_fn(256, 1, |x, _| Luma([x as u8]));
    let rgb = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
    let gray_alpha = ImageBuffer::from_fn(2, 1, |x, _| LumaA([0_u8, x as u8 * 128]));
    let rgba = ImageBuffer::from_fn(2, 1, |x, _| {
        if x == 0 {
            Rgba([150_u8, 55, 22, 0])
        } else {
            Rgba([0, 0, 0, 128])
        }
    });
    let pdf = export(
        &[page(gamma.clone()), page(rgb), page(gray_alpha), page(rgba)],
        None,
    );
    for number in [1, 2] {
        assert_eq!(
            samples(&pdf, number, "DeviceGray", 8, [256, 1]),
            *gamma.as_raw()
        );
    }
    for number in [3, 4] {
        assert_eq!(samples(&pdf, number, "DeviceGray", 8, [2, 1]), [255, 127]);
    }
}

#[test]
fn high_depth_scans_use_big_endian_samples_and_flatten_alpha_over_paper() {
    let gray = ImageBuffer::from_pixel(1, 1, Luma([0x12ab_u16]));
    let rgb = ImageBuffer::from_pixel(1, 1, Rgb([0x1234_u16, 0x7fff, 0xff00]));
    let gray_alpha = ImageBuffer::from_pixel(1, 1, LumaA([0_u16, 0x8000]));
    let rgba = ImageBuffer::from_fn(2, 1, |x, _| {
        Rgba([0_u16, 0x1357, 0xffff, if x == 0 { 0 } else { u16::MAX }])
    });
    let pdf = export(&[page(gray), page(rgb), page(gray_alpha), page(rgba)], None);
    assert_eq!(samples(&pdf, 1, "DeviceGray", 16, [1, 1]), [0x12, 0xab]);
    assert_eq!(
        samples(&pdf, 2, "DeviceRGB", 16, [1, 1]),
        [0x12, 0x34, 0x7f, 0xff, 0xff, 0]
    );
    assert_eq!(samples(&pdf, 3, "DeviceGray", 16, [1, 1]), [0x7f, 0xff]);
    assert_eq!(
        samples(&pdf, 4, "DeviceRGB", 16, [2, 1]),
        [255, 255, 255, 255, 255, 255, 0, 0, 0x13, 0x57, 255, 255]
    );
}

#[test]
fn protected_searchable_output_contains_only_the_rotated_crop() {
    let original = RgbImage::from_fn(5, 2, |x, y| match x {
        0 | 4 => Rgb([8, 22, 130]),
        _ => Rgb([(x + y * 10) as u8; 3]),
    });
    let mut crop = page(original).cropped_pixels([1, 0, 3, 2]).unwrap();
    crop.rotate(true);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rotated.pdf");
    let mut settings = ExportSettings::default();
    settings.recognition.provider = OcrProvider::Block;
    let password = "test-print";
    ExportFormat::SearchablePdf
        .write_with(&[crop], &path, &settings, false, Some(password))
        .unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert!(Document::load_mem(&bytes).unwrap().is_encrypted());
    let pdf =
        Document::load_mem_with_options(&bytes, LoadOptions::with_password(password)).unwrap();
    assert_eq!(
        samples(&pdf, 1, "DeviceGray", 8, [2, 3]),
        [11, 1, 12, 2, 13, 3]
    );
}

#[test]
fn real_color_and_explicit_recompression_still_use_jpeg() {
    let color = RgbImage::from_fn(17, 3, |x, y| {
        if x == 16 && y == 2 {
            Rgb([12, 13, 12])
        } else {
            Rgb([12; 3])
        }
    });
    let gray = ImageBuffer::from_pixel(17, 3, Luma([0x1234_u16]));
    for pdf in [
        export(&[page(color)], None),
        export(&[page(gray)], Some(100)),
    ] {
        let images = pdf.get_page_images(pdf.get_pages()[&1]).unwrap();
        assert_eq!(images[0].filters.as_ref().unwrap(), &["DCTDecode"]);
        assert_eq!(images[0].bits_per_component, Some(8));
        assert_eq!(images[0].color_space.as_deref(), Some("DeviceRGB"));
    }
}
