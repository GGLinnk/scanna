//! Shared display pixels for retained scans. The full-resolution snapshot stays separate.

use super::defaults::{PREVIEW_EDGE, THUMBNAIL_EDGE};
use image::{ColorType, DynamicImage, RgbaImage, buffer::ConvertBuffer, metadata::Cicp};
use lz4_flex::block;
use std::borrow::Cow;

pub(super) enum Preview {
    Pixels(DynamicImage),
    Packed {
        size: [u32; 2],
        color: ColorType,
        space: Cicp,
        bytes: Box<[u8]>,
    },
}

impl Preview {
    pub(super) fn new(image: DynamicImage) -> Self {
        let image = if image.width().max(image.height()) > PREVIEW_EDGE {
            image.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE)
        } else {
            image
        };
        // Downsample at the source depth before reducing the display channels.
        let image = match image.color() {
            ColorType::L8 | ColorType::L16 => DynamicImage::ImageLuma8(image.into_luma8()),
            ColorType::La8 | ColorType::La16 => DynamicImage::ImageLumaA8(image.into_luma_alpha8()),
            ColorType::Rgb8 | ColorType::Rgb16 | ColorType::Rgb32F => {
                DynamicImage::ImageRgb8(image.into_rgb8())
            }
            _ => DynamicImage::ImageRgba8(image.into_rgba8()),
        };
        let (width, height) = (image.width(), image.height());
        let color = image.color();
        let len = width as usize * height as usize * usize::from(color.bytes_per_pixel());
        let raw = image.as_bytes();
        if width.max(height) > THUMBNAIL_EDGE {
            // ImageBuffer may own more bytes than its visible rectangle.
            let bytes = block::compress(&raw[..len]);
            if bytes.len() < len {
                return Self::Packed {
                    size: [width, height],
                    color,
                    space: image.color_space(),
                    bytes: bytes.into_boxed_slice(),
                };
            }
        }
        Self::Pixels(if raw.len() == len {
            image
        } else {
            image.crop_imm(0, 0, width, height)
        })
    }

    pub(super) fn rgba(&self) -> Cow<'_, RgbaImage> {
        match self {
            Self::Pixels(DynamicImage::ImageRgba8(image)) => Cow::Borrowed(image),
            Self::Pixels(image) => Cow::Owned(expand_channels(image)),
            Self::Packed {
                size: [width, height],
                color,
                space,
                bytes,
            } => {
                let mut image = DynamicImage::new(*width, *height, *color);
                let pixels: &mut [u8] = match &mut image {
                    DynamicImage::ImageLuma8(p) => p,
                    DynamicImage::ImageLumaA8(p) => p,
                    DynamicImage::ImageRgb8(p) => p,
                    DynamicImage::ImageRgba8(p) => p,
                    _ => unreachable!("Preview::new packs only eight-bit channels"),
                };
                block::decompress_into(bytes, pixels)
                    .expect("The private block encodes exactly this immutable preview extent");
                image.set_rgb_primaries(space.primaries);
                image.set_transfer_function(space.transfer);
                Cow::Owned(match image {
                    DynamicImage::ImageRgba8(pixels) => pixels,
                    image => expand_channels(&image),
                })
            }
        }
    }
}

// Retained grayscale already has the display depth. Repeat each sample in RGB
// and copy its alpha directly, without a floating-point color conversion.
fn expand_channels(image: &DynamicImage) -> RgbaImage {
    match image {
        DynamicImage::ImageLuma8(gray) => gray.convert(),
        DynamicImage::ImageLumaA8(gray) => gray.convert(),
        _ => image.to_rgba8(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Page;
    use image::{GrayImage, ImageBuffer, Luma, LumaA, Rgb, Rgba, imageops};
    use std::sync::Arc;

    #[test]
    fn repetitive_scans_keep_every_display_channel_and_the_color_space() {
        let gray = ImageBuffer::from_pixel(240, 150, Luma([0x8123_u16]));
        let gray_alpha = ImageBuffer::from_pixel(240, 150, LumaA([0xb123_u16, 0x7fff]));
        let rgb = ImageBuffer::from_pixel(240, 150, Rgb([0x11a5_u16, 0xf0b6, 0x673c]));
        let rgba = ImageBuffer::from_pixel(240, 150, Rgba([0x1234_u16, 0xaaff, 0x00ff, 0]));
        for mut image in [
            DynamicImage::ImageLuma16(gray),
            DynamicImage::ImageLumaA16(gray_alpha),
            DynamicImage::ImageRgb16(rgb),
            DynamicImage::ImageRgba16(rgba),
        ] {
            image.set_rgb_primaries(Cicp::DISPLAY_P3.primaries);
            let expected = image.to_rgba8();
            let channels = image.color().channel_count();
            let stored = Preview::new(image);
            let Preview::Packed { bytes, color, .. } = &stored else {
                panic!("Repeated pixels must use less space than the raw channels");
            };
            assert_eq!(color.channel_count(), channels);
            assert!(bytes.len() < 240 * 150 * usize::from(channels));
            let actual = stored.rgba();
            assert_eq!(actual.as_ref(), &expected);
            assert_eq!(actual.color_space(), Cicp::DISPLAY_P3);
        }
    }

    #[test]
    fn noisy_strips_keep_only_visible_channels_when_packing_would_grow_them() {
        let samples: Vec<_> = (0..95_u8).collect();
        let gray = GrayImage::from_raw(95, 1, samples.clone()).unwrap();
        let preview = Preview::new(gray.into());
        let Preview::Pixels(image) = &preview else {
            panic!("Distinct grayscale pixels must stay in one byte per sample");
        };
        assert_eq!(image.as_bytes(), samples);
        let rgba = preview.rgba();
        for x in 0..95 {
            assert_eq!(rgba[(x, 0)], Rgba([x as u8, x as u8, x as u8, 255]));
        }

        let mut pixels: Vec<_> = samples.iter().flat_map(|&x| [x, 255 - x, x, x]).collect();
        let expected = RgbaImage::from_raw(95, 1, pixels.clone()).unwrap();
        pixels.extend([0; 4096]);
        let padded = RgbaImage::from_raw(95, 1, pixels).unwrap();
        let stored = Preview::new(padded.into());
        assert!(matches!(stored.rgba(), Cow::Borrowed(_)));
        assert_eq!(stored.rgba().as_ref(), &expected);
    }

    #[test]
    fn gray_previews_keep_every_intensity_and_opacity_with_or_without_compression() {
        // Repeat rows so the packed case covers the same gray and alpha pairs.
        let gray = GrayImage::from_fn(256, 512, |x, _| Luma([x as u8]));
        let transparent = ImageBuffer::from_fn(256, 512, |x, y| LumaA([x as u8, (y / 2) as u8]));
        for mut source in [
            DynamicImage::ImageLuma8(gray),
            DynamicImage::ImageLumaA8(transparent),
        ] {
            source.set_rgb_primaries(Cicp::DISPLAY_P3.primaries);
            let expected = source.to_rgba8();
            let raw = Preview::Pixels(source.clone());
            let packed = Preview::new(source);
            assert!(matches!(packed, Preview::Packed { .. }));
            for stored in [raw, packed] {
                let actual = stored.rgba();
                assert_eq!(actual.as_raw(), expected.as_raw());
                assert_eq!(actual.dimensions(), expected.dimensions());
                assert_eq!(actual.color_space(), Cicp::DISPLAY_P3);
            }
        }
    }

    #[test]
    fn downsampling_precedes_display_depth_conversion() {
        let source =
            DynamicImage::ImageLuma16(ImageBuffer::from_fn(PREVIEW_EDGE * 2, 20, |x, _| {
                Luma([if x.is_multiple_of(2) { 0_u16 } else { 129 }])
            }));
        let expected = source.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE).into_rgba8();
        let stored = Preview::new(source);
        assert_eq!(stored.rgba().as_ref(), &expected);
        assert_eq!(expected.dimensions(), (PREVIEW_EDGE, 10));
    }

    #[test]
    fn cropped_views_share_the_preview_and_survive_an_unreadable_snapshot() {
        let original = RgbaImage::from_fn(192, 48, |x, y| {
            Rgba([x as u8, (y % 4) as u8, 155, (x + 1) as u8])
        });
        let page = Page::from_image(original.clone().into(), "Book".into()).unwrap();
        let mut halves = page.regions(&Page::BOOK_SPREAD).unwrap();
        halves[1].rotate(true);
        assert!(
            halves
                .iter()
                .all(|half| Arc::ptr_eq(&page.preview, &half.preview))
        );
        assert!(matches!(&*page.preview, Preview::Packed { .. }));

        // Only this test owns the temporary snapshot.
        std::fs::write(page.snapshot_path(), []).unwrap();
        assert!(page.render().is_err());
        let right = imageops::crop_imm(&original, 96, 0, 96, 48).to_image();
        let thumb = imageops::thumbnail(&right, 72, 36);
        assert_eq!(halves[1].preview(), imageops::rotate90(&right));
        assert_eq!(halves[1].thumbnail(), imageops::rotate90(&thumb));
        assert_eq!(halves[1].uncropped_preview(), imageops::rotate90(&original));
        assert_eq!(
            halves[0].preview(),
            imageops::crop_imm(&original, 0, 0, 96, 48).to_image()
        );
        assert_eq!(page.preview(), original);
    }
}
