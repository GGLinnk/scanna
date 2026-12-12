//! Keep the invisible glyph positions and their searchable Unicode text in sync.

use std::collections::HashMap;

use pdf_writer::{
    Content, Name, Pdf, Ref, Str, TextStr,
    types::{SystemInfo, TextRenderingMode, UnicodeCmap},
};

use super::defaults::{CODES_PER_FONT, COURIER_ADVANCE, DESCENT, FIRST_CODE, OCR_FONT};
use crate::document::TextLayer;

/// Each page assigns one printable Courier code to each distinct character.
/// Ordinary ASCII words continue to use the document's shared font.
#[derive(Default)]
pub(super) struct Fonts {
    indices: HashMap<char, usize>,
    characters: Vec<char>,
}

impl Fonts {
    /// Map upright recognition coordinates back to the exact image rectangle in PDF points.
    pub(super) fn write(
        &mut self,
        content: &mut Content,
        layer: &TextLayer,
        [x, y, width, height]: [f32; 4],
    ) {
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
                .set_horizontal_scaling(100. * (right - left) * w / advance);
            if word.text.is_ascii() {
                content
                    .set_font(OCR_FONT, size)
                    .show(Str(word.text.as_bytes()));
            } else {
                self.show(content, &word.text, size);
            }
        }
        content.end_text().restore_state();
    }

    fn show(&mut self, content: &mut Content, word: &str, size: f32) {
        content
            .begin_marked_content_with_properties(Name(b"Span"))
            .properties()
            .actual_text(TextStr(word));
        let mut run = Vec::with_capacity(word.len());
        let mut font = None;
        for character in word.chars() {
            let index = *self.indices.entry(character).or_insert_with(|| {
                self.characters.push(character);
                self.characters.len() - 1
            });
            let group = index / CODES_PER_FONT;
            if font != Some(group) {
                if !run.is_empty() {
                    content.show(Str(&run));
                    run.clear();
                }
                content.set_font(Name(font_name(group).as_bytes()), size);
                font = Some(group);
            }
            run.push(FIRST_CODE + (index % CODES_PER_FONT) as u8);
        }
        content.show(Str(&run)).end_marked_content();
    }

    /// Readers that extract glyphs directly need the same text as ActualText.
    pub(super) fn finish(self, pdf: &mut Pdf, next: &mut Ref) -> Vec<(String, Ref)> {
        self.characters
            .chunks(CODES_PER_FONT)
            .enumerate()
            .map(|(index, characters)| {
                let reference = next.bump();
                let unicode = next.bump();
                let name = font_name(index);
                let info = SystemInfo {
                    registry: Str(b"Adobe"),
                    ordering: Str(b"UCS"),
                    supplement: 0,
                };
                let mut map = UnicodeCmap::<u8>::new(Name(name.as_bytes()), info);
                for (code, &character) in (FIRST_CODE..).zip(characters) {
                    map.pair(code, character);
                }
                pdf.stream(unicode, &map.finish());
                pdf.type1_font(reference)
                    .base_font(Name(b"Courier"))
                    .encoding_predefined(Name(b"WinAnsiEncoding"))
                    .to_unicode(unicode);
                (name, reference)
            })
            .collect()
    }
}

fn font_name(index: usize) -> String {
    format!("OCR{index}")
}
