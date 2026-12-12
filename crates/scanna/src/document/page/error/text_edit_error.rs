/// A correction cannot be matched to the original word positions.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextEditError {
    /// The output view no longer matches the original reading.
    #[error("The page changed. Read the current pages again.")]
    Changed,
    /// The edited text has a different number of lines.
    #[error("{}", line_breaks(*.expected))]
    LineCount {
        /// Number of lines in the recognized layer.
        expected: usize,
    },
    /// A replacement would move text between word boxes.
    #[error("Line {line}. Keep {expected} {} or edit spacing.", if *.expected == 1 { "word" } else { "words" })]
    WordCount {
        /// One-based line number.
        line: usize,
        /// Number of existing word boxes.
        expected: usize,
    },
    /// A control character would change the structure of the exported text.
    #[error("Remove control characters from line {line}.")]
    Control {
        /// One-based line number.
        line: usize,
    },
}

fn line_breaks(expected: usize) -> String {
    match expected {
        0 => "No text detected. Leave this page empty.".to_owned(),
        1 => "Keep all words on one line.".to_owned(),
        _ => format!("Keep the original line breaks ({expected} lines)."),
    }
}
