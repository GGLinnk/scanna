//! Shared display pixels for retained scans. The full-resolution snapshot stays separate.

use super::{
    PixelRegion,
    defaults::{PREVIEW_EDGE, THUMBNAIL_EDGE},
};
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

    pub(super) fn pixels(&self) -> Cow<'_, DynamicImage> {
        match self {
            Self::Pixels(image) => Cow::Borrowed(image),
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
                Cow::Owned(image)
            }
        }
    }
}

// Sample a borrowed rectangle so book halves need no full-size crop buffer.
pub(super) fn thumbnail(
    image: &DynamicImage,
    region: PixelRegion,
    width: u32,
    height: u32,
) -> DynamicImage {
    fn reduce<I>(pixels: &I, region: PixelRegion, width: u32, height: u32) -> DynamicImage
    where
        I: image::GenericImageView,
        I::Pixel: image::Pixel<Subpixel = u8> + 'static,
        DynamicImage: From<image::ImageBuffer<I::Pixel, Vec<u8>>>,
    {
        let view =
            image::imageops::crop_imm(pixels, region.x, region.y, region.width, region.height);
        image::imageops::thumbnail(&*view, width, height).into()
    }
    match image {
        DynamicImage::ImageLuma8(gray) => reduce(gray, region, width, height),
        DynamicImage::ImageLumaA8(gray) => reduce(gray, region, width, height),
        DynamicImage::ImageRgb8(rgb) => reduce(rgb, region, width, height),
        DynamicImage::ImageRgba8(rgba) => reduce(rgba, region, width, height),
        _ => reduce(image, region, width, height),
    }
}

// Repeat each grayscale sample in RGB and keep its alpha byte without a
// floating-point conversion. Existing RGBA storage can pass through unchanged.
pub(super) fn rgba(image: Cow<'_, DynamicImage>) -> Cow<'_, RgbaImage> {
    match image {
        Cow::Borrowed(DynamicImage::ImageRgba8(pixels)) => Cow::Borrowed(pixels),
        Cow::Owned(DynamicImage::ImageRgba8(pixels)) => Cow::Owned(pixels),
        other => Cow::Owned(match other.as_ref() {
            DynamicImage::ImageLuma8(gray) => gray.convert(),
            DynamicImage::ImageLumaA8(gray) => gray.convert(),
            image => image.to_rgba8(),
        }),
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
        let rgba16 = ImageBuffer::from_pixel(240, 150, Rgba([0x1234_u16, 0xaaff, 0x00ff, 0]));
        for mut image in [
            DynamicImage::ImageLuma16(gray),
            DynamicImage::ImageLumaA16(gray_alpha),
            DynamicImage::ImageRgb16(rgb),
            DynamicImage::ImageRgba16(rgba16),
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
            let actual = rgba(stored.pixels());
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
        let expanded = rgba(preview.pixels());
        for x in 0..95 {
            assert_eq!(expanded[(x, 0)], Rgba([x as u8, x as u8, x as u8, 255]));
        }

        let mut pixels: Vec<_> = samples.iter().flat_map(|&x| [x, 255 - x, x, x]).collect();
        let expected = RgbaImage::from_raw(95, 1, pixels.clone()).unwrap();
        pixels.extend([0; 4096]);
        let padded = RgbaImage::from_raw(95, 1, pixels).unwrap();
        let stored = Preview::new(padded.into());
        assert!(matches!(rgba(stored.pixels()), Cow::Borrowed(_)));
        assert_eq!(rgba(stored.pixels()).as_ref(), &expected);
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
                let actual = rgba(stored.pixels());
                assert_eq!(actual.as_raw(), expected.as_raw());
                assert_eq!(actual.dimensions(), expected.dimensions());
                assert_eq!(actual.color_space(), Cicp::DISPLAY_P3);
            }
        }
    }

    #[test]
    fn native_channels_match_rgba_for_each_turn_and_book_crop() {
        let pixels = RgbaImage::from_fn(192, 96, |x, y| {
            Rgba([x as u8, (y % 4) as u8, 151, (x + y % 4) as u8])
        });
        let source = DynamicImage::ImageRgba8(pixels);
        for mut image in [
            DynamicImage::ImageLuma8(source.to_luma8()),
            DynamicImage::ImageLumaA8(source.to_luma_alpha8()),
            DynamicImage::ImageRgb8(source.to_rgb8()),
            source,
        ] {
            image.set_rgb_primaries(Cicp::DISPLAY_P3.primaries);
            let mut reference = image.to_rgba8();
            let channels = image.color();
            let mut page = Page::from_image(image, "Book".into()).unwrap();
            let mut halves = page.regions(&Page::BOOK_SPREAD).unwrap();
            let mut crops =
                [0, 96].map(|x| imageops::crop_imm(&reference, x, 0, 96, 96).to_image());
            let mut tiles = crops
                .each_ref()
                .map(|crop| imageops::thumbnail(crop, 72, 72));
            let mut thumbnail = imageops::thumbnail(&reference, 72, 36);
            for _ in 0..4 {
                let display = page.display_preview();
                assert_eq!(display.color(), channels);
                assert_eq!(display.color_space(), Cicp::DISPLAY_P3);
                assert_eq!(display.to_rgba8(), reference);
                assert_eq!(page.thumbnail(), thumbnail);
                for (i, half) in halves.iter_mut().enumerate() {
                    assert_eq!(half.preview(), crops[i]);
                    assert_eq!(half.thumbnail(), tiles[i]);
                    assert_eq!(half.uncropped_preview(), reference);
                    half.rotate(true);
                    crops[i] = imageops::rotate90(&crops[i]);
                    tiles[i] = imageops::rotate90(&tiles[i]);
                }
                page.rotate(true);
                reference = imageops::rotate90(&reference);
                thumbnail = imageops::rotate90(&thumbnail);
            }
        }
    }

    #[test]
    fn unrotated_small_rgb_previews_borrow_the_retained_pixels() {
        let page = Page::from_image(DynamicImage::new_rgb8(48, 36), "Card".into()).unwrap();
        assert!(matches!(
            page.display_preview(),
            Cow::Borrowed(DynamicImage::ImageRgb8(_))
        ));
    }

    #[test]
    fn downsampling_precedes_display_depth_conversion() {
        let source =
            DynamicImage::ImageLuma16(ImageBuffer::from_fn(PREVIEW_EDGE * 2, 20, |x, _| {
                Luma([if x.is_multiple_of(2) { 0_u16 } else { 129 }])
            }));
        let expected = source.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE).into_rgba8();
        let stored = Preview::new(source);
        assert_eq!(rgba(stored.pixels()).as_ref(), &expected);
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
