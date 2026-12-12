//! Reject uniform patches and isolated letter predictions on solid horizontal rules.

use image::RgbImage;

pub(super) fn has_signal(
    pixels: &RgbImage,
    [left, top, right, bottom]: [i32; 4],
    text: &str,
) -> bool {
    let x = |v: i32| (v.max(0) as u32).min(pixels.width());
    let y = |v: i32| (v.max(0) as u32).min(pixels.height());
    let columns = x(left)..x(right);
    let rows = y(top)..y(bottom);
    let Some(background) = pixels.get_pixel_checked(columns.start, rows.start) else {
        return false;
    };
    let clear = |row| {
        columns
            .clone()
            .all(|col| pixels.get_pixel(col, row) == background)
    };
    let Some(first) = rows.clone().find(|&row| !clear(row)) else {
        return false;
    };
    // A bar may be punctuation or a non-Latin glyph. Only challenge isolated ASCII letters.
    if !matches!(text.as_bytes(), [letter] if letter.is_ascii_alphabetic()) {
        return true;
    }
    !horizontal_bars(pixels, columns, rows, first)
}

fn horizontal_bars(
    pixels: &RgbImage,
    columns: std::ops::Range<u32>,
    rows: std::ops::Range<u32>,
    first: u32,
) -> bool {
    let background = pixels.get_pixel(columns.start, rows.start);
    // A clipped stroke, a broken outline or a second color might belong to a real glyph.
    if first == rows.start || pixels.get_pixel(columns.start, first) != background {
        return false;
    }
    let mut shortest = u32::MAX;
    let mut length = 0;
    let mut ink = None;
    for col in columns.clone() {
        let color = pixels.get_pixel(col, first);
        if color == background {
            if length > 0 {
                shortest = shortest.min(length);
                length = 0;
            }
        } else {
            if *ink.get_or_insert(color) != color {
                return false;
            }
            length += 1;
        }
    }
    if length != 0 {
        return false;
    }
    let same = |row| {
        columns
            .clone()
            .all(|col| pixels.get_pixel(col, row) == pixels.get_pixel(col, first))
    };
    let end = (first + 1..rows.end).find(|&row| !same(row));
    let Some(end) = end else {
        return false;
    };
    // A vertical stem such as a capital I may be a solid rectangle.
    shortest > end - first
        && (end..rows.end).all(|row| {
            columns
                .clone()
                .all(|col| pixels.get_pixel(col, row) == background)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn only_complete_horizontal_bars_contradict_an_isolated_letter() {
        let mut pixels = RgbImage::from_pixel(50, 30, Rgb([235; 3]));
        let ink = Rgb([33, 70, 111]);
        let bounds = [0, 0, 50, 30];
        for left in [4, 27] {
            for y in 10..16 {
                for x in left..left + 16 {
                    pixels.put_pixel(x, y, ink);
                }
            }
            assert!(!has_signal(&pixels, bounds, "L"));
        }
        for recognized in ["-", "=", "一", "1", "III", "É", "—"] {
            assert!(has_signal(&pixels, bounds, recognized));
        }
        for clipped in [
            [4, 0, 50, 30],
            [0, 10, 50, 30],
            [0, 0, 50, 16],
            [0, 0, 39, 30],
        ] {
            assert!(has_signal(&pixels, clipped, "L"));
        }
        for y in 3..10 {
            for x in 4..7 {
                pixels.put_pixel(x, y, ink);
            }
        }
        assert!(has_signal(&pixels, [0, 0, 25, 30], "L"));
        assert!(has_signal(&pixels, [0, 0, 10, 9], "I"));
    }

    #[test]
    fn a_real_vertical_stem_and_antialiased_marks_keep_the_prediction() {
        let mut pixels = RgbImage::from_pixel(30, 40, Rgb([255; 3]));
        for y in 8..32 {
            for x in 14..16 {
                pixels.put_pixel(x, y, Rgb([0; 3]));
            }
        }
        assert!(has_signal(&pixels, [-20, 0, 32, 49], "I"));
        let mut rotated = image::imageops::rotate90(&pixels);
        assert!(!has_signal(&rotated, [0, 0, 40, 30], "T"));
        rotated.put_pixel(9, 14, Rgb([72; 3]));
        assert!(has_signal(&rotated, [0, 0, 40, 30], "T"));
    }

    #[test]
    fn uniform_regions_are_rejected_without_dropping_isolated_letters() {
        let mut pixels = RgbImage::from_pixel(120, 80, image::Rgb([250; 3]));
        assert!(!has_signal(&pixels, [-3, 0, 120, 110], "A"));
        assert!(!has_signal(&pixels, [130, 94, 140, 110], "A"));
        pixels.put_pixel(50, 22, image::Rgb([42; 3]));
        assert!(has_signal(&pixels, [49, 15, 51, 32], "A"));
    }
}
