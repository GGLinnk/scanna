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

#[test]
fn gray_adjustments_preserve_every_sample_even_when_the_range_is_narrow() {
    let source = ImageBuffer::from_fn(256, 256, |x, y| Luma([(x + y * 256) as u16]));
    let neutral = Cleanup {
        levels: scanna::Levels {
            curve: vec![[37, 37], [128, 128], [215, 215]],
            hue: 35,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(apply(source.clone(), neutral).as_luma16() == Some(&source));
    let scan = ImageBuffer::from_fn(7, 1, |x, _| Luma([30000 + x as u16]));
    let stretched = apply(
        scan,
        Cleanup {
            levels: scanna::Levels {
                automatic: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let pixels = stretched.as_luma16().unwrap();
    for x in 0..7 {
        let expected = (x as f64 * 65535. / 6.).round() as u16;
        assert_eq!(pixels[(x, 0)][0], expected);
    }
}

#[test]
fn balance_uses_only_the_crop_and_keeps_adjacent_samples_distinct() {
    let scan = ImageBuffer::from_fn(6, 1, |x, _| match x {
        0 | 5 => Rgb([u16::MAX; 3]),
        _ => Rgb([12000 + x as u16, 3002, 0]),
    });
    let result = apply(
        scan,
        Cleanup {
            pixel_crop: Some([1, 0, 4, 1]),
            white_balance: true,
            ..Default::default()
        },
    );
    let pixels = result.as_rgb16().unwrap();
    assert_eq!(pixels.dimensions(), (4, 1));
    for x in 0..4 {
        let expected = ((12001 + x) * 65535 / 12004) as u16;
        assert_eq!(pixels[(x, 0)].0, [expected, u16::MAX, 0]);
    }
}

#[test]
fn profile_shifts_and_brightness_use_the_same_scale_for_both_depths() {
    let transform =
        scanna::ColorProfile::try_from([[0., 0., 1., 0.], [0., 1., 0., -1.], [1., 0., 0., 1.]])
            .unwrap();
    let settings = Cleanup {
        levels: scanna::Levels {
            channels: [2, 0, -1],
            ..Default::default()
        },
        brightness: 1,
        color_profile: Some(transform),
        ..Default::default()
    };
    let deep = ImageBuffer::from_pixel(1, 1, Rgb([1000_u16, 4112, 19191]));
    let scaled = apply(deep, settings.clone());
    assert_eq!(
        scaled.as_rgb16().unwrap()[(0, 0)].0,
        [19191, 4112, 1000 + 4 * 257]
    );
    let byte = ImageBuffer::from_pixel(1, 1, Rgb([3_u8, 16, 74]));
    assert_eq!(
        apply(byte, settings).as_rgb8().unwrap()[(0, 0)].0,
        [74, 16, 7]
    );
}

#[test]
fn restoration_retains_channel_depth_until_deliberate_paper_thresholding() {
    use scanna::{Film, Reduction};

    let source = ImageBuffer::from_fn(72, 34, |x, y| {
        let v = (1701 + x * 477 + y * 573) as u16;
        Rgb([v, v / 2, u16::MAX - v])
    });
    for (tone, film) in [
        (Tone::Sepia, Film::ColorNegative),
        (Tone::Blue, Film::MonoNegative),
        (Tone::Color, Film::Slide),
    ] {
        let result = apply(
            source.clone(),
            Cleanup {
                tone,
                film,
                descreen_dpi: Some(98),
                grain: Reduction::Light,
                dust: Reduction::Medium,
                sharpen: true,
                angle_tenths: -53,
                contrast: 12,
                deskew: true,
                ..Default::default()
            },
        );
        let pixels = result.as_rgb16().unwrap();
        assert!(pixels.width() > source.width());
        assert!(pixels.as_raw().iter().any(|v| v % 257 != 0));
        assert_eq!(pixels[(0, 0)][tone_index(tone)], u16::MAX);
    }
    let paper = apply(
        source,
        Cleanup {
            tone: Tone::Document,
            ..Default::default()
        },
    );
    assert!(
        paper
            .as_luma8()
            .unwrap()
            .as_raw()
            .iter()
            .all(|v| matches!(v, 0 | 255))
    );
}

fn tone_index(tone: Tone) -> usize {
    if tone == Tone::Blue { 2 } else { 0 }
}
