//! Check sample precision across compatible editing operations.

use image::{DynamicImage, ImageBuffer, Luma, LumaA, Rgb, Rgba};
use scanna::{Cleanup, Page, Resize, Tone};

fn apply(image: impl Into<DynamicImage>, cleanup: Cleanup) -> DynamicImage {
    let source = Page::from_image(image.into(), "Scan".into()).unwrap();
    cleanup.apply(&source).unwrap().unwrap().render().unwrap()
}

#[test]
fn gray_mirror_and_flip_preserve_low_bytes_and_reject_blank_pages() {
    let image = ImageBuffer::from_fn(9, 3, |x, y| Luma([0x1234_u16 + (x + 9 * y) as u16]));
    let settings = Cleanup {
        tone: Tone::Gray,
        mirror: true,
        flip: true,
        trim: true,
        skip_blank: true,
        ..Default::default()
    };
    let expected = image::imageops::rotate180(&image);
    let result = apply(image, settings.clone());
    assert_eq!(result.as_luma16(), Some(&expected));
    let white = ImageBuffer::from_pixel(5, 2, LumaA([0_u16, 0]));
    let source = Page::from_image(white.into(), "Blank".into()).unwrap();
    assert!(settings.apply(&source).unwrap().is_none());
}

#[test]
fn transparent_scans_are_composited_at_source_precision_before_toning() {
    let gray = ImageBuffer::from_pixel(1, 1, LumaA([0_u16, 0x8001]));
    let negative = Cleanup {
        tone: Tone::Negative,
        ..Default::default()
    };
    assert_eq!(
        apply(gray, negative).as_luma16().unwrap()[(0, 0)][0],
        0x8001
    );
    let rgb = ImageBuffer::from_fn(2, 1, |x, _| {
        Rgba([
            0x1234_u16,
            0xabcd,
            0xfffe,
            if x == 0 { 0 } else { u16::MAX },
        ])
    });
    let result = apply(
        rgb,
        Cleanup {
            mirror: true,
            ..Default::default()
        },
    );
    let pixels = result.as_rgb16().unwrap();
    assert_eq!(pixels[(0, 0)], Rgb([0x1234, 0xabcd, 0xfffe]));
    assert_eq!(pixels[(1, 0)], Rgb([u16::MAX; 3]));
}

#[test]
fn color_to_gray_and_resizing_keep_sixteen_bit_output() {
    let rgb = ImageBuffer::from_pixel(6, 4, Rgb([0x2849_u16, 0x8240, 0x0042]));
    let expected = image::imageops::grayscale(&rgb);
    let gray = apply(
        rgb,
        Cleanup {
            tone: Tone::Gray,
            ..Default::default()
        },
    );
    assert_eq!(gray.as_luma16(), Some(&expected));
    let resized = apply(
        gray,
        Cleanup {
            resize: Resize {
                width: Some(3),
                height: None,
            },
            ..Default::default()
        },
    );
    assert_eq!(resized.as_luma16().unwrap().dimensions(), (3, 2));
}
