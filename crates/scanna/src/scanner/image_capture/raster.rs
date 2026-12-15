use image::{DynamicImage, GrayImage, ImageBuffer, RgbImage, Rgba, RgbaImage};

use crate::scanner::acquisition::preview::{dimensions, source_coordinate};

const MONOCHROME: usize = 0;
const GRAYSCALE: usize = 1;
const RGB: usize = 2;
const RGB_CHANNELS: usize = 3;
const BYTE_BITS: usize = u8::BITS as usize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    channels: usize,
    depth: usize,
}

impl Layout {
    pub(super) fn new(kind: usize, depth: usize) -> Option<Self> {
        let channels = match (kind, depth) {
            (MONOCHROME, 1) | (GRAYSCALE, 1 | 2 | 4 | 8 | 16) => 1,
            (RGB, 8 | 16) => RGB_CHANNELS,
            _ => return None,
        };
        Some(Self { channels, depth })
    }

    pub(super) fn channels(self) -> usize {
        self.channels
    }
}

pub(super) struct Band {
    pub(super) size: [u32; 2],
    pub(super) first: u32,
    pub(super) rows: u32,
    pub(super) layout: Layout,
    pub(super) stride: usize,
    pub(super) big_endian: bool,
    pub(super) bytes: Vec<u8>,
}

impl Band {
    pub(super) fn decoded_bytes(&self) -> u64 {
        let pixels = u64::from(self.size[0]) * u64::from(self.size[1]);
        let pixel_bytes = self.layout.channels * self.layout.depth.div_ceil(BYTE_BITS);
        pixels.saturating_mul(pixel_bytes as u64)
    }
}

pub(super) struct Raster {
    size: [u32; 2],
    layout: Layout,
    rows: u32,
    pixels: Vec<u8>,
    overview: RgbaImage,
}

impl Raster {
    pub(super) fn new(band: &Band) -> Result<Self, &'static str> {
        if band.size.contains(&0) || band.first != 0 {
            return Err("The scanner returned an invalid first band.");
        }
        let [width, height] = band.size;
        let (w, h) = dimensions(width, height);
        Ok(Self {
            size: band.size,
            layout: band.layout,
            rows: 0,
            pixels: Vec::new(),
            overview: RgbaImage::new(w, h),
        })
    }

    pub(super) fn append(&mut self, band: Band) -> Result<(), &'static str> {
        let end = band
            .first
            .checked_add(band.rows)
            .ok_or("The scanner band extends past the page.")?;
        if band.size != self.size
            || band.layout != self.layout
            || band.first != self.rows
            || band.rows == 0
            || end > self.size[1]
        {
            return Err("The scanner returned inconsistent or missing rows.");
        }
        let width = self.size[0] as usize;
        let layout = self.layout;
        let row_bytes = (width * layout.channels * layout.depth).div_ceil(BYTE_BITS);
        if band.stride < row_bytes || band.bytes.len() / band.stride < band.rows as usize {
            return Err("The scanner returned an incomplete row.");
        }
        let stored_row = width * layout.channels * layout.depth.div_ceil(BYTE_BITS);
        let required = stored_row
            .checked_mul(band.rows as usize)
            .ok_or("The scanner band is too large.")?;
        self.pixels
            .try_reserve(required)
            .map_err(|_| "Memory was insufficient for the scanned page.")?;
        for line in band
            .bytes
            .chunks_exact(band.stride)
            .take(band.rows as usize)
        {
            let row = &line[..row_bytes];
            match layout.depth {
                16 => {
                    for pair in row.as_chunks::<2>().0 {
                        let value = if band.big_endian {
                            u16::from_be_bytes(*pair)
                        } else {
                            u16::from_le_bytes(*pair)
                        };
                        self.pixels.extend_from_slice(&value.to_ne_bytes());
                    }
                }
                8 => self.pixels.extend_from_slice(row),
                bits => {
                    let mask = (1_u8 << bits) - 1;
                    self.pixels.extend((0..width).map(|x| {
                        let bit = x * bits;
                        let sample =
                            (row[bit / BYTE_BITS] >> (BYTE_BITS - bits - bit % BYTE_BITS)) & mask;
                        sample * (u8::MAX / mask)
                    }));
                }
            }
        }
        let (w, h) = self.overview.dimensions();
        let first = (u64::from(self.rows) * u64::from(h)).div_ceil(u64::from(self.size[1])) as u32;
        let last = (u64::from(end) * u64::from(h)).div_ceil(u64::from(self.size[1])) as u32;
        for y in first..last {
            let row = source_coordinate(y, self.size[1], h) as usize * stored_row;
            for x in 0..w {
                let source_x = source_coordinate(x, self.size[0], w) as usize;
                let offset = row + source_x * layout.channels * layout.depth.div_ceil(BYTE_BITS);
                let value = |channel: usize| {
                    let channel = channel.min(layout.channels - 1);
                    if layout.depth == 16 {
                        let i = offset + channel * size_of::<u16>();
                        u16::from_ne_bytes([self.pixels[i], self.pixels[i + 1]]).to_be_bytes()[0]
                    } else {
                        self.pixels[offset + channel]
                    }
                };
                self.overview
                    .put_pixel(x, y, Rgba([value(0), value(1), value(2), u8::MAX]));
            }
        }
        self.rows = end;
        Ok(())
    }

    pub(super) fn preview(&self) -> (RgbaImage, [u32; 2]) {
        (self.overview.clone(), self.size)
    }

    pub(super) fn complete(&self) -> bool {
        self.rows == self.size[1]
    }

    pub(super) fn into_image(self) -> Result<DynamicImage, &'static str> {
        let [width, height] = self.size;
        let image = if self.layout.depth == 16 {
            let samples = self
                .pixels
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_ne_bytes)
                .collect();
            if self.layout.channels == 1 {
                ImageBuffer::from_raw(width, height, samples).map(DynamicImage::ImageLuma16)
            } else {
                ImageBuffer::from_raw(width, height, samples).map(DynamicImage::ImageRgb16)
            }
        } else if self.layout.channels == 1 {
            GrayImage::from_raw(width, height, self.pixels).map(DynamicImage::ImageLuma8)
        } else {
            RgbImage::from_raw(width, height, self.pixels).map(DynamicImage::ImageRgb8)
        };
        image.ok_or("The scanner returned an incomplete page.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(kind: usize, depth: usize, row: u32, bytes: Vec<u8>) -> Band {
        Band {
            size: [2, 2],
            first: row,
            rows: 1,
            layout: Layout::new(kind, depth).unwrap(),
            stride: bytes.len(),
            big_endian: true,
            bytes,
        }
    }

    #[test]
    fn the_first_band_describes_the_whole_unpacked_page() {
        assert_eq!(band(MONOCHROME, 1, 0, vec![0]).decoded_bytes(), 4);
        assert_eq!(band(GRAYSCALE, 16, 0, vec![]).decoded_bytes(), 8);
        let mut color = band(RGB, 16, 0, vec![]);
        assert_eq!(color.decoded_bytes(), 24);
        color.size = [u32::MAX; 2];
        assert_eq!(color.decoded_bytes(), u64::MAX);
    }

    #[test]
    fn partial_bands_show_only_received_rows_and_keep_sixteen_bit_rgb_samples() {
        let line = vec![
            0x12, 0x34, 0xab, 0xcd, 0xff, 0xee, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0, 0,
        ];
        let first = band(RGB, 16, 0, line.clone());
        let mut raster = Raster::new(&first).unwrap();
        raster.append(first).unwrap();
        let (preview, extent) = raster.preview();
        assert_eq!(extent, [2, 2]);
        assert_eq!(preview.get_pixel(0, 0).0, [0x12, 0xab, 0xff, 255]);
        assert_eq!(preview.get_pixel(0, 1).0, [0; 4]);
        assert!(!raster.complete());
        raster.append(band(RGB, 16, 1, line)).unwrap();
        assert!(raster.complete());
        let image = raster.into_image().unwrap();
        assert_eq!(
            image.as_rgb16().unwrap().get_pixel(0, 1).0,
            [0x1234, 0xabcd, 0xffee]
        );
    }

    #[test]
    fn packed_monochrome_drops_padding_and_rejects_missing_rows() {
        let first = band(MONOCHROME, 1, 0, vec![0b1000_0000, 0xff]);
        let mut raster = Raster::new(&first).unwrap();
        raster.append(first).unwrap();
        assert!(raster.append(band(MONOCHROME, 1, 0, vec![0, 0])).is_err());
        raster
            .append(band(MONOCHROME, 1, 1, vec![0b0100_0000, 0xff]))
            .unwrap();
        assert_eq!(
            raster.into_image().unwrap().into_luma8().as_raw(),
            &[255, 0, 0, 255]
        );
        assert!(Layout::new(5, 16).is_none());
    }
}
