use crate::document::TextLayer;
use pdf_writer::{Content, Name, Str, TextStr, types::TextRenderingMode};

pub(super) const FONT: Name<'static> = Name(b"OCR");
const COURIER_ADVANCE: f32 = 0.6;
const DESCENT: f32 = 0.18;

/// Map upright recognition coordinates back to the exact image rectangle in PDF points.
pub(super) fn write(content: &mut Content, layer: &TextLayer, [x, y, width, height]: [f32; 4]) {
    let (matrix, w, h) = match layer.turns {
        1 => ([0., 1., -1., 0., x + width, y], height, width),
        2 => ([-1., 0., 0., -1., x + width, y + height], width, height),
        3 => ([0., -1., 1., 0., x, y + height], height, width),
        _ => ([1., 0., 0., 1., x, y], width, height),
    };
    content
        .save_state()
        .transform(matrix)
        .begin_text()
        .set_text_rendering_mode(TextRenderingMode::Invisible);
    for word in layer.lines.iter().flatten() {
        let [left, top, right, bottom] = word.bounds;
        if left >= right || top >= bottom || word.text.is_empty() {
            continue;
        }
        let size = (bottom - top) * h;
        let advance = COURIER_ADVANCE * word.text.chars().count() as f32 * size;
        let baseline = (1. - bottom) * h + DESCENT * size;
        content
            .set_text_matrix([1., 0., 0., 1., left * w, baseline])
            .set_font(FONT, size)
            .set_horizontal_scaling(100. * (right - left) * w / advance);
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
    content.end_text().restore_state();
}
