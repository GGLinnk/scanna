mod constants;
mod transmission;

use constants::{BLUE, GRAY, GREEN, RED, RGB, RGB_CHANNELS};
use image::{DynamicImage, GrayImage, ImageBuffer, RgbImage, Rgba, RgbaImage};

use crate::scanner::{
    ScannerError,
    acquisition::preview::{dimensions, source_coordinate},
};

use super::api::Parameters;

pub(super) struct Frame {
    params: Parameters,
    bytes: Vec<u8>,
}

impl Frame {
    fn preview_row(&self, y: u32) -> Option<&[u8]> {
        let stride = usize::try_from(self.params.bytes_per_line).ok()?;
        let start = (y as usize).checked_mul(stride)?;
        self.bytes.get(start..start.checked_add(stride)?)
    }

    // Each group of eight RGB pixels occupies a red byte, a green byte and a blue byte.
    fn binary_sample(&self, row: &[u8], index: usize) -> Option<u8> {
        let channels = self.params.channels();
        let pixel = index / channels;
        let bits = u8::BITS as usize;
        let offset = pixel / bits * channels + index % channels;
        let bit = row.get(offset)? >> (bits - 1 - pixel % bits) & 1;
        // Only a one-bit gray frame encodes black as one.
        let level = bit ^ u8::from(self.params.format == GRAY);
        Some(level * u8::MAX)
    }

    fn preview_sample(&self, row: &[u8], index: usize) -> Option<u8> {
        match self.params.depth {
            1 => self.binary_sample(row, index),
            8 => row.get(index).copied(),
            16 => {
                let offset = index.checked_mul(size_of::<u16>())?;
                let word = u16::from_ne_bytes(row.get(offset..offset + 2)?.try_into().ok()?);
                Some((word >> u8::BITS) as u8)
            }
            _ => None,
        }
    }

    pub(super) fn dimensions(&self) -> Result<(u32, u32, usize), ScannerError> {
        let width = u32::try_from(self.params.pixels_per_line).map_err(|_| ScannerError::Raster)?;
        let stride =
            usize::try_from(self.params.bytes_per_line).map_err(|_| ScannerError::Raster)?;
        if width == 0 || stride == 0 || !self.bytes.len().is_multiple_of(stride) {
            return Err(ScannerError::Raster);
        }
        let rows = u32::try_from(self.bytes.len() / stride).map_err(|_| ScannerError::Raster)?;
        if rows == 0 || (self.params.lines >= 0 && rows != self.params.lines as u32) {
            return Err(ScannerError::Raster);
        }
        Ok((width, rows, stride))
    }

    fn samples(&self) -> Result<Vec<u16>, ScannerError> {
        let (width, height, stride) = self.dimensions()?;
        let row_samples = (width as usize)
            .checked_mul(self.params.channels())
            .ok_or(ScannerError::Raster)?;
        let samples = row_samples
            .checked_mul(height as usize)
            .ok_or(ScannerError::Raster)?;
        let mut output = Vec::new();
        output
            .try_reserve_exact(samples)
            .map_err(|_| ScannerError::Raster)?;
        for line in self.bytes.chunks_exact(stride) {
            if self.params.depth == 1 {
                for index in 0..row_samples {
                    let sample = self
                        .binary_sample(line, index)
                        .ok_or(ScannerError::Raster)?;
                    output.push(u16::from(sample));
                }
            } else if self.params.depth == u8::BITS as i32 {
                let data = line.get(..row_samples).ok_or(ScannerError::Raster)?;
                output.extend(data.iter().copied().map(u16::from));
            } else if self.params.depth == u16::BITS as i32 {
                let data = line
                    .get(..row_samples * size_of::<u16>())
                    .ok_or(ScannerError::Raster)?;
                output.extend(
                    data.as_chunks::<2>()
                        .0
                        .iter()
                        .copied()
                        .map(u16::from_ne_bytes),
                );
            } else {
                return Err(ScannerError::Raster);
            }
        }
        Ok(output)
    }
}

pub(super) fn preview(frames: &[Frame]) -> Option<crate::scanner::ScanFrame> {
    let first = frames.first()?;
    let width = u32::try_from(first.params.pixels_per_line)
        .ok()
        .filter(|n| *n > 0)?;
    let stride = usize::try_from(first.params.bytes_per_line)
        .ok()
        .filter(|n| *n > 0)?;
    let available = u32::try_from(first.bytes.len() / stride)
        .ok()
        .filter(|n| *n > 0)?;
    let height = u32::try_from(first.params.lines)
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(available);
    let (w, h) = dimensions(width, height);
    let mut image = RgbaImage::new(w, h);
    for frame in frames {
        for (y, output) in image.rows_mut().enumerate() {
            let Some(row) = frame.preview_row(source_coordinate(y as u32, height, h)) else {
                continue;
            };
            for (x, pixel) in output.enumerate() {
                let x = source_coordinate(x as u32, width, w) as usize;
                match frame.params.format {
                    GRAY => {
                        let value = frame.preview_sample(row, x)?;
                        *pixel = Rgba([value, value, value, u8::MAX]);
                    }
                    RGB => {
                        let i = x * RGB_CHANNELS;
                        *pixel = Rgba([
                            frame.preview_sample(row, i)?,
                            frame.preview_sample(row, i + 1)?,
                            frame.preview_sample(row, i + 2)?,
                            u8::MAX,
                        ]);
                    }
                    RED | GREEN | BLUE => {
                        pixel[(frame.params.format - RED) as usize] =
                            frame.preview_sample(row, x)?;
                        pixel[3] = u8::MAX;
                    }
                    _ => return None,
                }
            }
        }
    }
    Some((image, [width, height]))
}

pub(super) fn decode(frames: &[Frame]) -> Result<DynamicImage, ScannerError> {
    let first = frames.first().ok_or(ScannerError::Raster)?;
    let (width, height, _) = first.dimensions()?;
    let depth = first.params.depth;
    let is_color = first.params.format != GRAY;
    let samples = if frames.len() == 1 && matches!(first.params.format, GRAY | RGB) {
        first.samples()?
    } else if frames.len() == RGB_CHANNELS {
        let mut planes = Vec::new();
        for color in [RED, GREEN, BLUE] {
            let frame = frames
                .iter()
                .find(|frame| frame.params.format == color)
                .ok_or(ScannerError::Raster)?;
            let (w, h, _) = frame.dimensions()?;
            if [w, h] != [width, height] || frame.params.depth != depth {
                return Err(ScannerError::Raster);
            }
            planes.push(frame.samples()?);
        }
        (0..planes[0].len())
            .flat_map(|index| planes.iter().map(move |plane| plane[index]))
            .collect()
    } else {
        return Err(ScannerError::Raster);
    };

    if depth == u16::BITS as i32 {
        if is_color {
            ImageBuffer::from_raw(width, height, samples).map(DynamicImage::ImageRgb16)
        } else {
            ImageBuffer::from_raw(width, height, samples).map(DynamicImage::ImageLuma16)
        }
    } else {
        let samples = samples.into_iter().map(|value| value as u8).collect();
        if is_color {
            RgbImage::from_raw(width, height, samples).map(DynamicImage::ImageRgb8)
        } else {
            GrayImage::from_raw(width, height, samples).map(DynamicImage::ImageLuma8)
        }
    }
    .ok_or(ScannerError::Raster)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(format: i32, sample: u8) -> Frame {
        Frame {
            params: Parameters {
                format,
                pixels_per_line: 1,
                bytes_per_line: 1,
                lines: 1,
                depth: 8,
                last_frame: 0,
            },
            bytes: vec![sample],
        }
    }

    #[test]
    fn a_repeated_plane_cannot_replace_or_extend_a_page() {
        let planes = [
            plane(RED, 7),
            plane(RED, 3),
            plane(GREEN, 5),
            plane(BLUE, 9),
        ];
        assert!(matches!(decode(&planes), Err(ScannerError::Raster)));
        assert!(matches!(decode(&planes[..3]), Err(ScannerError::Raster)));
        assert!(matches!(decode(&planes[..2]), Err(ScannerError::Raster)));
    }

    fn packed_color(bytes: Vec<u8>) -> Frame {
        Frame {
            params: Parameters {
                format: RGB,
                pixels_per_line: 9,
                bytes_per_line: bytes.len() as i32,
                lines: 1,
                depth: 1,
                last_frame: 1,
            },
            bytes,
        }
    }

    #[test]
    fn one_bit_color_uses_one_byte_per_channel_for_eight_pixels() {
        let frames = [packed_color(vec![
            0b1000_1001,
            0b0100_1010,
            0b0010_1011,
            0x7f,
            0x80,
            0x7f,
            0xff,
        ])];
        let expected = [
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [0, 0, 0],
            [255, 255, 255],
            [0, 0, 0],
            [0, 255, 255],
            [255, 0, 255],
            [0, 255, 0],
        ];
        let (live, size) = preview(&frames).unwrap();
        assert_eq!(size, [9, 1]);
        let page = decode(&frames).unwrap().into_rgb8();
        for (x, [r, g, b]) in expected.into_iter().enumerate() {
            assert_eq!(live.get_pixel(x as u32, 0).0, [r, g, b, 255]);
            assert_eq!(page.get_pixel(x as u32, 0).0, [r, g, b]);
        }
    }

    #[test]
    fn a_partial_rgb_triplet_cannot_supply_the_last_pixel() {
        let frames = [packed_color(vec![0; 5])];
        assert!(matches!(decode(&frames), Err(ScannerError::Raster)));
        assert!(preview(&frames).is_none());
    }

    #[test]
    fn one_bit_frames_drop_padding_and_preserve_rows() {
        let frame = Frame {
            params: Parameters {
                pixels_per_line: 3,
                bytes_per_line: 2,
                lines: 2,
                depth: 1,
                ..Default::default()
            },
            bytes: vec![0b1010_0000, 0xff, 0b0100_0000, 0xff],
        };
        assert_eq!(
            decode(&[frame]).unwrap().into_luma8().as_raw(),
            &[0, 255, 0, 255, 0, 255]
        );
    }

    #[test]
    fn partial_scan_displays_only_received_complete_rows() {
        let frame = Frame {
            params: Parameters {
                pixels_per_line: 2,
                bytes_per_line: 2,
                lines: 3,
                depth: 8,
                ..Default::default()
            },
            bytes: vec![20, 200, 17],
        };
        let (image, extent) = preview(&[frame]).unwrap();
        assert_eq!(extent, [2, 3]);
        assert_eq!(image.dimensions(), (2, 3));
        assert_eq!(image.get_pixel(1, 0).0, [200, 200, 200, 255]);
        assert_eq!(image.get_pixel(0, 1).0, [0; 4]);
    }
}
