//! Decode every layout with a separate Rust implementation after writing to disk.

use image::{DynamicImage, ImageBuffer, Rgba};
use scanna::{DocumentError, ExportFormat, ExportSettings, Page};
use std::fs;

fn sample() -> DynamicImage {
    DynamicImage::ImageRgba16(ImageBuffer::from_fn(113, 55, |x, y| {
        Rgba([
            (x * 497 + y * 113) as u16,
            (y * 813 + x * 41) as u16,
            ((x + y) * 377) as u16,
            (x * 139 + y * 1013) as u16,
        ])
    }))
}

#[test]
fn jpeg_xl_preserves_layout_and_alpha_at_every_depth() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("page.jxl");
    let source = sample();
    for original in [
        DynamicImage::ImageLuma8(source.to_luma8()),
        DynamicImage::ImageLumaA8(source.to_luma_alpha8()),
        DynamicImage::ImageRgb8(source.to_rgb8()),
        DynamicImage::ImageRgba8(source.to_rgba8()),
        DynamicImage::ImageLuma16(source.to_luma16()),
        DynamicImage::ImageLumaA16(source.to_luma_alpha16()),
        DynamicImage::ImageRgb16(source.to_rgb16()),
        source,
    ] {
        let color = original.color();
        let pages = [Page::from_image(original.clone(), "Sample".into()).unwrap()];
        let mut automatic = Vec::new();
        let mut previous_error = u64::MAX;
        for quality in [None, Some(100), Some(1), Some(90)] {
            let settings = ExportSettings {
                jpeg_quality: Some(12),
                jpeg_xl_quality: quality,
                ..Default::default()
            };
            ExportFormat::JpegXl
                .write_with(&pages, &path, &settings, true, None)
                .unwrap();
            let bytes = fs::read(&path).unwrap();
            let decoded = Page::from_encoded(&bytes, "Copy".into())
                .unwrap()
                .render()
                .unwrap();
            assert_eq!(decoded.color(), color);
            assert_eq!(decoded.width(), original.width());
            assert_eq!(decoded.height(), original.height());
            if quality.is_none() {
                automatic = bytes.clone();
            }
            if matches!(quality, None | Some(100)) {
                assert!(automatic == bytes);
                assert!(original.as_bytes() == decoded.as_bytes(), "{color:?}");
                continue;
            }

            let mut error = 0_u64;
            for (input, output) in original
                .to_rgba16()
                .pixels()
                .zip(decoded.to_rgba16().pixels())
            {
                assert_eq!(input[3], output[3], "{color:?} at {quality:?}");
                for channel in 0..3 {
                    error += u64::from(input[channel].abs_diff(output[channel]));
                }
            }
            assert!(
                error > 0 && error < previous_error,
                "{color:?} at {quality:?}: {error}"
            );
            previous_error = error;
        }
    }
}

#[test]
fn lossless_gray_and_alpha_keep_both_sides_of_the_signed_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("alpha.jxl");
    let levels = [0, 1, 32767, 32768, 32769, 65535];
    let original = DynamicImage::ImageLumaA16(ImageBuffer::from_fn(6, 6, |x, y| {
        image::LumaA([levels[x as usize], levels[y as usize]])
    }));
    let page = Page::from_image(original.clone(), "Gray".into()).unwrap();
    ExportFormat::JpegXl.write(&[page], &path).unwrap();
    let copy = Page::from_encoded(&fs::read(path).unwrap(), "Copy".into()).unwrap();
    assert_eq!(copy.render().unwrap(), original);
}

#[test]
fn invalid_jpeg_xl_quality_leaves_the_previous_document_intact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kept.jxl");
    fs::write(&path, b"saved document").unwrap();
    let pages = [Page::from_image(sample(), "Sample".into()).unwrap()];
    for level in [0, 101, u8::MAX] {
        let settings = ExportSettings {
            jpeg_xl_quality: Some(level),
            ..Default::default()
        };
        assert!(matches!(
            ExportFormat::JpegXl.write_with(&pages, &path, &settings, true, None),
            Err(DocumentError::InvalidProcessing)
        ));
        assert_eq!(fs::read(&path).unwrap(), b"saved document");
    }
}
