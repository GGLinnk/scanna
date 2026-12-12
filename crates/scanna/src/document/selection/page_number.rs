use std::num::NonZeroUsize;

/// A one-based page number in the document before an edit.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct PageNumber(NonZeroUsize);

impl PageNumber {
    /// Returns a page number for a positive value.
    pub fn new(number: usize) -> Option<Self> {
        NonZeroUsize::new(number).map(Self)
    }

    /// Converts a zero-based position if its page number fits.
    pub fn from_index(index: usize) -> Option<Self> {
        Self::new(index.checked_add(1)?)
    }

    /// Returns the zero-based position.
    pub fn index(self) -> usize {
        self.0.get() - 1
    }
}

impl std::str::FromStr for PageNumber {
    type Err = super::PageSelectionError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(super::number(value)?).ok_or(super::PageSelectionError::InvalidEntry)
    }
}
