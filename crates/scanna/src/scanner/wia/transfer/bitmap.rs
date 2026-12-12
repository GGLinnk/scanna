use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    ops::Range,
    path::PathBuf,
};

use image::{ImageFormat, RgbaImage};

use crate::scanner::acquisition::preview::{dimensions, source_coordinate};

// BITMAPFILEHEADER followed by the common prefix of BITMAPINFOHEADER.
const HEADER_BYTES: usize = 54;
const HEIGHT: Range<usize> = 22..26;
const IMAGE_SIZE: Range<usize> = 34..38;
const MAX_HEADER_BYTES: usize = 1024 * 1024;
const MAX_ROW_BYTES: usize = 16 * 1024 * 1024;

pub(super) struct Bitmap {
    path: PathBuf,
    written: Vec<Range<u64>>,
    changed: Option<Range<u64>>,
    sampled: Option<RgbaImage>,
}

impl Bitmap {
    pub(super) fn new(path: PathBuf) -> Self {
        Self {
            path,
            written: Vec::new(),
            changed: None,
            sampled: None,
        }
    }

    pub(super) fn record(&mut self, mut write: Range<u64>) {
        let changed = self.changed.get_or_insert_with(|| write.clone());
        changed.start = changed.start.min(write.start);
        changed.end = changed.end.max(write.end);
        let start = self
            .written
            .partition_point(|range| range.end < write.start);
        let end = self
            .written
            .partition_point(|range| range.start <= write.end);
        for overlap in &self.written[start..end] {
            write.start = write.start.min(overlap.start);
            write.end = write.end.max(overlap.end);
        }
        self.written.splice(start..end, [write]);
    }

    pub(super) fn truncate(&mut self, size: u64) {
        if self.written.last().is_some_and(|last| last.end > size) {
            self.sampled = None;
            self.changed = Some(0..size);
        }
        self.written.retain(|range| range.start < size);
        if let Some(last) = self.written.last_mut() {
            last.end = last.end.min(size);
        }
    }

    fn contains(&self, range: Range<u64>) -> bool {
        let index = self.written.partition_point(|item| item.end <= range.start);
        self.written
            .get(index)
            .is_some_and(|item| item.start <= range.start && item.end >= range.end)
    }

    pub(super) fn preview(&mut self) -> Option<crate::scanner::ScanFrame> {
        let changed = self.changed.clone()?;
        if !self.contains(0..HEADER_BYTES as u64) {
            return None;
        }
        let mut file = File::open(&self.path).ok()?;
        let mut header = [0; HEADER_BYTES];
        file.read_exact(&mut header).ok()?;
        let u32_field = |field: Range<usize>| u32::from_le_bytes(header[field].try_into().unwrap());
        let offset = u32_field(10..14) as usize;
        let info_size = u32_field(14..18);
        let width = i32::from_le_bytes(header[18..22].try_into().unwrap());
        let signed_height = i32::from_le_bytes(header[HEIGHT].try_into().unwrap());
        let depth = u16::from_le_bytes(header[28..30].try_into().unwrap());
        let compression = u32_field(30..34);
        if &header[..2] != b"BM"
            || info_size < 40
            || width <= 0
            || signed_height == 0
            || !(HEADER_BYTES..=MAX_HEADER_BYTES).contains(&offset)
            || !self.contains(0..offset as u64)
            || !matches!(depth, 1 | 4 | 8 | 16 | 24 | 32)
            || !matches!(compression, 0 | 3)
        {
            return None;
        }

        let width = width as u32;
        let height = signed_height.unsigned_abs();
        let stride = (u64::from(width) * u64::from(depth)).div_ceil(32) * 4;
        let row_bytes = usize::try_from(stride)
            .ok()
            .filter(|size| *size <= MAX_ROW_BYTES)?;
        let (w, h) = dimensions(width, height);
        let previous = self
            .sampled
            .take()
            .filter(|image| image.dimensions() == (w, h) && changed.start >= offset as u64);
        let refresh_all = previous.is_none();
        let mut preview = previous.unwrap_or_else(|| RgbaImage::new(w, h));
        let mut row_bmp = vec![0; offset + row_bytes];
        row_bmp[..HEADER_BYTES].copy_from_slice(&header);
        file.read_exact(&mut row_bmp[HEADER_BYTES..offset]).ok()?;
        // Decode one delivered row with the original palette and bit masks.
        let file_size = u32::try_from(row_bmp.len()).ok()?;
        row_bmp[2..6].copy_from_slice(&file_size.to_le_bytes());
        row_bmp[HEIGHT].copy_from_slice(&1i32.to_le_bytes());
        row_bmp[IMAGE_SIZE].copy_from_slice(&(row_bytes as u32).to_le_bytes());

        let mut has_pixels = false;
        for (y, output) in preview.rows_mut().enumerate() {
            let y = source_coordinate(y as u32, height, h);
            let row = if signed_height > 0 { height - 1 - y } else { y };
            let start = offset as u64 + u64::from(row) * stride;
            if !refresh_all && (start >= changed.end || start + stride <= changed.start) {
                continue;
            }
            if !self.contains(start..start + stride) {
                continue;
            }
            file.seek(SeekFrom::Start(start)).ok()?;
            file.read_exact(&mut row_bmp[offset..]).ok()?;
            let pixels = image::load_from_memory_with_format(&row_bmp, ImageFormat::Bmp)
                .ok()?
                .into_rgba8();
            for (x, pixel) in output.enumerate() {
                *pixel = *pixels.get_pixel(source_coordinate(x as u32, width, w), 0);
            }
            has_pixels = true;
        }
        self.changed = None;
        let published = has_pixels.then(|| (preview.clone(), [width, height]));
        self.sampled = Some(preview);
        published
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn seeked_bmp_bands_show_at_their_native_position_without_unwritten_rows() {
        let file = tempfile::Builder::new().suffix(".bmp").tempfile().unwrap();
        let rgb = RgbImage::from_fn(3, 4, |x, y| Rgb([x as u8, y as u8, 41]));
        rgb.save(file.path()).unwrap();
        let bytes = std::fs::read(file.path()).unwrap();
        let offset = u32::from_le_bytes(bytes[10..14].try_into().unwrap()) as u64;
        let stride = (bytes.len() as u64 - offset) / 4;
        let mut bitmap = Bitmap::new(file.path().into());
        bitmap.record(0..offset);
        bitmap.record(offset + 2 * stride..offset + 3 * stride);
        let (image, extent) = bitmap.preview().unwrap();
        assert_eq!(extent, [3, 4]);
        assert_eq!(image.get_pixel(2, 1).0, [2, 1, 41, 255]);
        assert_eq!(image.get_pixel(2, 2).0, [0; 4]);
        bitmap.record(offset..offset + 2 * stride);
        bitmap.record(offset + 3 * stride..bytes.len() as u64);
        assert_eq!(
            bitmap.preview().unwrap().0,
            image::open(file.path()).unwrap().into_rgba8()
        );
    }
}
