/// Recognized word in normalized reading coordinates, measured from the top left.
#[derive(serde::Serialize, Clone, Debug)]
pub struct Word {
    /// Printed text recognized within the box.
    pub text: String,
    /// Left, top, right and bottom edges in the upright image.
    pub bounds: [f32; 4],
}

/// Reading order and placement relative to the rendered page.
#[derive(serde::Serialize, Clone, Debug, Default)]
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

    pub(super) fn score(&self) -> usize {
        self.lines
            .iter()
            .flatten()
            .map(|word| {
                let letters = word
                    .text
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .count();
                letters.saturating_sub(1)
                    + usize::from(letters > 1 && word.text.contains(char::is_lowercase))
            })
            .sum()
    }
}
