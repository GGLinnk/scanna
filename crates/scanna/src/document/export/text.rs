use crate::document::TextLayer;
use pdf_writer::{Content, Name, Str, TextStr, types::TextRenderingMode};

pub(super) const FONT: Name<'static> = Name(b"OCR");
const COURIER_ADVANCE: f32 = 0.6;
const DESCENT: f32 = 0.18;

/// Map upright recognition coordinates back to the exact image rectangle in PDF points.
pub(super) fn write(content: &mut Content, layer: &TextLayer, [x, y, width, height]: [f32; 4]) {
    let point = |u: f32, v: f32| {
        let (u, v) = match layer.turns {
            1 => (v, 1.0 - u),
            2 => (1.0 - u, 1.0 - v),
            3 => (1.0 - v, u),
            _ => (u, v),
        };
        [x + u * width, y + (1.0 - v) * height]
    };
    content
        .begin_text()
        .set_font(FONT, 1.)
        .set_text_rendering_mode(TextRenderingMode::Invisible);
    for word in layer.lines.iter().flatten() {
        let [left, top, right, bottom] = word.bounds;
        if left >= right || top >= bottom || word.text.is_empty() {
            continue;
        }
        let [ox, oy] = point(left, bottom);
        let [rx, ry] = point(right, bottom);
        let [tx, ty] = point(left, top);
        let advance = COURIER_ADVANCE * word.text.chars().count() as f32;
        let (dx, dy) = (tx - ox, ty - oy);
        content.set_text_matrix([
            (rx - ox) / advance,
            (ry - oy) / advance,
            dx,
            dy,
            ox + dx * DESCENT,
            oy + dy * DESCENT,
        ]);
        if word.text.is_ascii() {
            content.show(Str(word.text.as_bytes()));
        } else {
            // The invisible Courier glyphs supply advances, ActualText keeps Unicode intact.
            let glyphs: Vec<_> = word
                .text
                .chars()
                .map(|c| u8::try_from(c).unwrap_or(b'?'))
                .collect();
            content
                .begin_marked_content_with_properties(Name(b"Span"))
                .properties()
                .actual_text(TextStr(&word.text));
            content.show(Str(&glyphs)).end_marked_content();
        }
    }
    content.end_text();
}
