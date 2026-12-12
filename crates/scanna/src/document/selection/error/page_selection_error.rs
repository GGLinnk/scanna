/// A page list cannot be applied to the current document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PageSelectionError {
    /// An entry is missing or is not a positive page number or range.
    #[error("Use whole page numbers starting at 1, like 1, 3-5")]
    InvalidEntry,
    /// The end of a range precedes its start.
    #[error("Start each range with the smaller page number")]
    Descending,
    /// One or more views or positions changed while a group edit was pending.
    #[error("The selected pages changed")]
    Changed,
    /// The document is empty.
    #[error("Add pages before making a selection")]
    EmptyDocument,
    /// At least one number exceeds the current page count.
    #[error("Choose page numbers from 1 to {count}")]
    OutOfBounds {
        /// Number of pages in the document.
        count: usize,
    },
}
