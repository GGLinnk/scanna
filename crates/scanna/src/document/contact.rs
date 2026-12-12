//! Numbered contact sheets from the final visible view of each page.

use super::{DocumentError, Page, processing::flatten};
use image::{DynamicImage, Rgb, RgbImage, imageops};
use imageproc::{drawing::draw_filled_rect_mut, rect::Rect};

const CELL_WIDTH: u32 = 284;
const MAX_HEIGHT: u32 = 296;
const MARGIN: u32 = 12;
const LABEL: u32 = 32;
const WHITE: Rgb<u8> = Rgb([255; 3]);
const PAPER: Rgb<u8> = Rgb([241, 244, 248]);
const RULE: Rgb<u8> = Rgb([188, 198, 211]);
const INK: Rgb<u8> = Rgb([38, 57, 81]);

/// Layout for a numbered PNG overview of a group.
///
/// Each sheet contains at most one grid.
/// Additional pages continue on subsequent sheets in the same group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ContactSheet {
    /// Number of thumbnails across a full row.
    pub columns: u8,
    /// Maximum number of rows before starting the next sheet.
    pub rows: u8,
}

impl Default for ContactSheet {
    fn default() -> Self {
        Self {
            columns: 4,
            rows: 5,
        }
    }
}

impl ContactSheet {
    /// Maximum column count for a bounded output canvas.
    pub const MAX_COLUMNS: u8 = 10;
    /// Maximum row count for a bounded output canvas.
    pub const MAX_ROWS: u8 = 12;

    /// Checks that the grid is nonempty and within the supported limits.
    pub fn valid(self) -> bool {
        (1..=Self::MAX_COLUMNS).contains(&self.columns) && (1..=Self::MAX_ROWS).contains(&self.rows)
    }

    /// Number of thumbnails that fit on a full sheet.
    pub fn capacity(self) -> usize {
        usize::from(self.columns) * usize::from(self.rows)
    }

    /// Renders a sheet in reading order with one-based page numbers.
    ///
    /// The last sheet omits unused rows and keeps the original aspect ratios.
    /// Only rendered crops contribute pixels to the thumbnails.
    ///
    /// # Errors
    ///
    /// Empty input, invalid numbering, an overfull grid or unreadable pages prevent rendering.
    pub fn render(self, pages: &[Page], first: usize) -> Result<Page, DocumentError> {
        if pages.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        if !self.valid()
            || first == 0
            || pages.len() > self.capacity()
            || first.checked_add(pages.len() - 1).is_none()
        {
            return Err(DocumentError::ContactSheet);
        }
        let columns = u32::from(self.columns).min(pages.len() as u32);
        let row_heights = pages
            .chunks(columns as usize)
            .map(|row| {
                let tallest = row
                    .iter()
                    .map(|page| {
                        let [width, height] = page.dimensions();
                        (u64::from(height) * u64::from(CELL_WIDTH - 2 * MARGIN))
                            .div_ceil(u64::from(width))
                            .min(u64::from(MAX_HEIGHT)) as u32
                    })
                    .max()
                    .unwrap_or(MAX_HEIGHT);
                tallest + MARGIN * 2 + LABEL
            })
            .collect::<Vec<_>>();
        let mut sheet = RgbImage::from_pixel(
            MARGIN * 2 + columns * CELL_WIDTH,
            MARGIN * 2 + row_heights.iter().sum::<u32>(),
            PAPER,
        );
        let mut top = MARGIN;
        for (index, page) in pages.iter().enumerate() {
            let row = index / columns as usize;
            if row > 0 && index.is_multiple_of(columns as usize) {
                top += row_heights[row - 1];
            }
            let row_height = row_heights[row];
            let left = MARGIN + (index as u32 % columns) * CELL_WIDTH;
            let image = flatten(
                page.render()?
                    .thumbnail(CELL_WIDTH - 2 * MARGIN, row_height - LABEL - 2 * MARGIN),
            );
            let x = left + (CELL_WIDTH - image.width()) / 2;
            let y = top + (row_height - LABEL - image.height()) / 2;
            let frame =
                Rect::at(x as i32 - 1, y as i32 - 1).of_size(image.width() + 2, image.height() + 2);
            draw_filled_rect_mut(&mut sheet, frame, RULE);
            imageops::replace(&mut sheet, &image, i64::from(x), i64::from(y));
            number(&mut sheet, left, top + row_height - LABEL, first + index);
        }
        let mut output = Page::from_image(DynamicImage::ImageRgb8(sheet), "Contact sheet".into())?;
        output.set_dpi(Some([150., 150.]));
        Ok(output)
    }
}

// Five columns of seven pixels per digit keep labels independent of system fonts.
fn number(image: &mut RgbImage, left: u32, top: u32, value: usize) {
    const DIGITS: [[u8; 7]; 10] = [
        [14, 17, 19, 21, 25, 17, 14],
        [4, 12, 4, 4, 4, 4, 14],
        [14, 17, 1, 2, 4, 8, 31],
        [30, 1, 1, 14, 1, 1, 30],
        [2, 6, 10, 18, 31, 2, 2],
        [31, 16, 16, 30, 1, 1, 30],
        [6, 8, 16, 30, 17, 17, 14],
        [31, 1, 2, 4, 8, 8, 8],
        [14, 17, 17, 14, 17, 17, 14],
        [14, 17, 17, 15, 1, 2, 12],
    ];
    let digits = value.to_string();
    let width = 12 * digits.len() as u32 + 14;
    let x = left + (CELL_WIDTH - width) / 2;
    draw_filled_rect_mut(
        image,
        Rect::at(x as i32, top as i32).of_size(width, 24),
        WHITE,
    );
    for (index, digit) in digits.bytes().enumerate() {
        let start = x + 8 + index as u32 * 12;
        for (row, bits) in DIGITS[usize::from(digit - b'0')].iter().enumerate() {
            for column in 0..5 {
                if bits & (16 >> column) != 0 {
                    let x = start + column * 2;
                    let y = top + 5 + row as u32 * 2;
                    draw_filled_rect_mut(image, Rect::at(x as i32, y as i32).of_size(2, 2), INK);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_pixels_survive_cropping_and_turning() {
        let red = Rgb([255, 0, 0]);
        let blue = Rgb([0, 0, 255]);
        let source = RgbImage::from_fn(1600, 300, |x, _| if x < 800 { red } else { blue });
        let original = Page::from_image(DynamicImage::ImageRgb8(source), "Scan".into()).unwrap();
        let mut cropped = original.cropped_pixels([800, 0, 800, 300]).unwrap();
        cropped.rotate(true);
        let grid = ContactSheet::default();
        let sheet = grid.render(&[cropped], 1).unwrap();
        assert_eq!(sheet.dpi(), Some([150., 150.]));
        let pixels = sheet.render().unwrap().into_rgb8();
        let middle = pixels.width() / 2;
        assert_eq!(*pixels.get_pixel(middle, 50), blue);
        assert_eq!(*pixels.get_pixel(50, 170), PAPER);
        assert!(!pixels.pixels().any(|pixel| *pixel == red));
        assert!(pixels.pixels().any(|pixel| *pixel == INK));
    }

    #[test]
    fn empty_overfull_and_overflowing_sheets_are_rejected() {
        let page = Page::from_image(DynamicImage::new_rgb8(5, 6), "Page".into()).unwrap();
        let grid = ContactSheet {
            columns: 1,
            rows: 1,
        };
        assert!(grid.render(&[], 1).is_err());
        assert!(grid.render(std::slice::from_ref(&page), 0).is_err());
        let pair = [page.clone(), page];
        assert!(grid.render(&pair, 1).is_err());
        assert!(ContactSheet::default().render(&pair, usize::MAX).is_err());
    }
}
