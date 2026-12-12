/// Recognized word in normalized reading coordinates, measured from the top left.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Word {
    /// Printed text recognized within the box.
    pub text: String,
    /// Left, top, right and bottom edges in the upright image.
    pub bounds: [f32; 4],
}

/// Reading order and placement relative to the rendered page.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TextLayer {
    /// Clockwise quarter turns from displayed pixels to upright text.
    pub turns: u8,
    /// Lines ordered from the top of the upright page.
    pub lines: Vec<Vec<Word>>,
}

impl TextLayer {
    /// Joins words with spaces and lines with newlines.
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(|line| {
                line.iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    // Some readers recognize a sideways page while leaving its word boxes vertical.
    // Prefer horizontal runs when two orientations return equally legible text.
    pub(super) fn score(&self, width: u32, height: u32) -> (usize, usize) {
        let mut quality = 0;
        let mut horizontal = 0;
        for word in self.lines.iter().flatten() {
            let letters = word.text.chars().filter(|c| c.is_alphanumeric()).count();
            quality += letters.saturating_sub(1)
                + usize::from(letters > 1 && word.text.contains(char::is_lowercase));
            let [left, top, right, bottom] = word.bounds;
            if letters > 1 && (right - left) * width as f32 > (bottom - top) * height as f32 {
                horizontal += letters;
            }
        }
        (quality, horizontal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_text_prefers_horizontal_word_boxes_in_pixel_coordinates() {
        let layer = TextLayer {
            turns: 0,
            lines: vec![vec![Word {
                text: "Scanna".into(),
                bounds: [0.1, 0.2, 0.3, 0.4],
            }]],
        };
        assert!(layer.score(1600, 800) > layer.score(800, 1600));
    }
}
