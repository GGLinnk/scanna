//! Read separated upright dot-matrix capitals and digits on a light background.

use super::Word;
use crate::document::glyph::{CAPITALS, DIGITS};
use image::RgbImage;
use std::ops::Range;

fn runs(length: u32, occupied: impl Fn(u32) -> bool) -> Vec<Range<u32>> {
    let mut spans = Vec::new();
    let mut start = None;
    for position in 0..=length {
        if position < length && occupied(position) {
            start.get_or_insert(position);
        } else if let Some(left) = start.take() {
            spans.push(left..position);
        }
    }
    spans
}

fn identify(rows: [u8; 7]) -> Option<char> {
    let mut best = 3;
    let mut winner = None;
    for (letter, pattern) in ('A'..='Z').zip(CAPITALS).chain(('0'..='9').zip(DIGITS)) {
        let distance = rows
            .iter()
            .zip(pattern)
            .map(|(a, b)| (a ^ b).count_ones())
            .sum::<u32>();
        if distance < best {
            winner = Some(letter);
            best = distance;
        } else if distance == best {
            winner = None;
        }
    }
    winner
}

fn glyph(pixels: &RgbImage, x: &Range<u32>, y: &Range<u32>) -> Option<char> {
    let width = x.end - x.start;
    let height = y.end - y.start;
    // The stems of I and 1 occupy only the middle three columns.
    let narrow = width * 7 < height * 4;
    let columns = if narrow { 3 } else { 5 };
    if width < columns || width * 7 > height * 6 || width * 7 < height * 2 {
        return None;
    }
    let rows = std::array::from_fn(|row| {
        let top = y.start + (2 * row as u32 + 1) * height / 14;
        let mut bits = 0;
        for column in 0..columns {
            let left = x.start + (2 * column + 1) * width / (2 * columns);
            if ink(pixels, left, top) {
                bits |= 16 >> (column + u32::from(narrow));
            }
        }
        bits
    });
    identify(rows)
}

fn ink(image: &RgbImage, x: u32, y: u32) -> bool {
    let [red, green, blue] = image.get_pixel(x, y).0.map(u16::from);
    red + 2 * green + blue < 512
}

pub(super) fn read(pixels: &RgbImage) -> Vec<Vec<Word>> {
    let (width, height) = pixels.dimensions();
    let bands = runs(height, |y| (0..width).any(|x| ink(pixels, x, y)));
    let mut lines = Vec::new();
    for y in bands {
        let h = y.end - y.start;
        if h < 7 {
            continue;
        }
        let spans = runs(width, |x| y.clone().any(|row| ink(pixels, x, row)));
        let mut words = Vec::<Word>::new();
        let mut right = None;
        for span in spans {
            let Some(letter) = glyph(pixels, &span, &y) else {
                // A failed match must not join fragments of different words.
                right = None;
                continue;
            };
            let end = span.end as f32 / width as f32;
            if right.is_some_and(|last| (span.start - last) * 7 <= h * 3)
                && let Some(word) = words.last_mut()
            {
                word.text.push(letter);
                word.bounds[2] = end;
            } else {
                words.push(Word {
                    text: letter.to_string(),
                    bounds: [
                        span.start as f32 / width as f32,
                        y.start as f32 / height as f32,
                        end,
                        y.end as f32 / height as f32,
                    ],
                });
            }
            right = Some(span.end);
        }
        if !words.is_empty() {
            lines.push(words);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_patterns_are_distinct_and_solid_blocks_are_rejected() {
        for (letter, pattern) in ('A'..='Z').zip(CAPITALS).chain(('0'..='9').zip(DIGITS)) {
            assert_eq!(identify(pattern), Some(letter));
        }
        assert_eq!(identify([31; 7]), None);
        assert!(read(&RgbImage::new(100, 140)).is_empty());
    }
}
