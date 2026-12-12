//! Encode only the visible page, preserving grayscale and high-depth scans.

use std::io::Write;

use flate2::{Compression, write::ZlibEncoder};
use image::DynamicImage;
use pdf_writer::{Filter, Pdf, Ref};

use crate::document::{
    DocumentError,
    export::{defaults::BYTE_BITS, format::encode_jpeg},
    pixels::{over_white, over_white16},
};

pub(super) enum Samples {
    Jpeg(Vec<u8>),
    Binary(Vec<u8>),
    Gray8(Vec<u8>),
    Gray16(Vec<u8>),
    Rgb16(Vec<u8>),
}

impl Samples {
    pub(super) fn encode(
        image: &DynamicImage,
        dpi: Option<[f32; 2]>,
        quality: Option<u8>,
    ) -> Result<Self, DocumentError> {
        if quality.is_none() {
            let width = image.width() as usize;
            match image {
                DynamicImage::ImageLuma8(gray) => {
                    return Self::gray(width, gray.iter().copied());
                }
                DynamicImage::ImageLumaA8(gray) => {
                    return Self::gray(
                        width,
                        gray.pixels().map(|p| {
                            let [v, a] = p.0;
                            over_white([v, v, v, a])[0]
                        }),
                    );
                }
                DynamicImage::ImageRgb8(rgb) => {
                    if let Some(result) = Self::neutral(width, rgb.pixels().map(|p| p.0)) {
                        return result;
                    }
                }
                DynamicImage::ImageRgba8(rgba) => {
                    if let Some(result) =
                        Self::neutral(width, rgba.pixels().map(|p| over_white(p.0)))
                    {
                        return result;
                    }
                }
                DynamicImage::ImageLuma16(gray) => {
                    return compress(width, gray.iter().copied().map(u16::to_be_bytes))
                        .map(Self::Gray16);
                }
                DynamicImage::ImageLumaA16(gray) => {
                    return compress(
                        width,
                        gray.pixels().map(|p| {
                            let [v, a] = p.0;
                            over_white16(v, a).to_be_bytes()
                        }),
                    )
                    .map(Self::Gray16);
                }
                DynamicImage::ImageRgb16(rgb) => {
                    return compress(width, rgb.pixels().map(|p| rgb_bytes(p.0))).map(Self::Rgb16);
                }
                DynamicImage::ImageRgba16(rgba) => {
                    return compress(
                        width,
                        rgba.pixels().map(|p| {
                            let [r, g, b, a] = p.0;
                            rgb_bytes([r, g, b].map(|v| over_white16(v, a)))
                        }),
                    )
                    .map(Self::Rgb16);
                }
                _ => {}
            }
        }
        let mut bytes = Vec::new();
        encode_jpeg(image, dpi, quality, &mut bytes)?;
        Ok(Self::Jpeg(bytes))
    }

    fn neutral(
        width: usize,
        values: impl Iterator<Item = [u8; 3]> + Clone,
    ) -> Option<Result<Self, DocumentError>> {
        values
            .clone()
            .all(|[r, g, b]| r == g && g == b)
            .then(|| Self::gray(width, values.map(|[v, _, _]| v)))
    }

    fn gray(
        width: usize,
        mut values: impl Iterator<Item = u8> + Clone,
    ) -> Result<Self, DocumentError> {
        if !values.clone().all(|v| matches!(v, 0 | u8::MAX)) {
            return compress(width, values.map(|v| [v])).map(Self::Gray8);
        }

        // Each PDF row starts on a byte boundary, most significant bit first.
        let mut stream = ZlibEncoder::new(Vec::new(), Compression::default());
        let mut row = vec![0; width.div_ceil(BYTE_BITS)];
        while let Some(first) = values.next() {
            row.fill(0);
            for (x, v) in std::iter::once(first)
                .chain(values.by_ref().take(width - 1))
                .enumerate()
            {
                if v == u8::MAX {
                    row[x / BYTE_BITS] |= 1 << (BYTE_BITS - 1 - x % BYTE_BITS);
                }
            }
            stream.write_all(&row).map_err(DocumentError::Write)?;
        }
        stream
            .finish()
            .map(Self::Binary)
            .map_err(DocumentError::Write)
    }

    pub(super) fn write(self, pdf: &mut Pdf, reference: Ref, [width, height]: [u32; 2]) {
        let (data, bits, filter) = match &self {
            Self::Jpeg(bytes) => (bytes, u8::BITS, Filter::DctDecode),
            Self::Binary(bytes) => (bytes, 1, Filter::FlateDecode),
            Self::Gray8(bytes) => (bytes, u8::BITS, Filter::FlateDecode),
            Self::Gray16(bytes) | Self::Rgb16(bytes) => (bytes, u16::BITS, Filter::FlateDecode),
        };
        let mut object = pdf.image_xobject(reference, data);
        object.filter(filter);
        object.width(width as i32);
        object.height(height as i32);
        object.bits_per_component(bits as i32);
        match self {
            Self::Jpeg(_) | Self::Rgb16(_) => object.color_space().device_rgb(),
            Self::Binary(_) | Self::Gray8(_) | Self::Gray16(_) => {
                object.color_space().device_gray()
            }
        }
    }
}

fn rgb_bytes([r, g, b]: [u16; 3]) -> [u8; 6] {
    let [r0, r1] = r.to_be_bytes();
    let [g0, g1] = g.to_be_bytes();
    let [b0, b1] = b.to_be_bytes();
    [r0, r1, g0, g1, b0, b1]
}

fn compress<const N: usize>(
    width: usize,
    mut samples: impl Iterator<Item = [u8; N]>,
) -> Result<Vec<u8>, DocumentError> {
    let mut stream = ZlibEncoder::new(Vec::new(), Compression::default());
    let mut row = Vec::with_capacity(width * N);
    loop {
        row.clear();
        row.extend(samples.by_ref().take(width).flatten());
        if row.is_empty() {
            return stream.finish().map_err(DocumentError::Write);
        }
        stream.write_all(&row).map_err(DocumentError::Write)?;
    }
}
