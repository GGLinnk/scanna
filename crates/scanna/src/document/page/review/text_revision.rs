use super::TextReview;
use crate::{DocumentError, PageNumber};

/// A portable text draft for one numbered output page.
///
/// Serialize this record before editing and verify it against a fresh review before applying it.
/// The fingerprint detects stale drafts and is not an authenticity check.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextRevision {
    page: PageNumber,
    fingerprint: String,
    /// Editable text in reading order with one line per recognized line.
    pub text: String,
}

impl TextRevision {
    /// Checks the output number, visible pixels and original word positions and contents.
    ///
    /// # Errors
    ///
    /// Returns an image error if the source cannot be rendered for comparison.
    pub fn matches(&self, number: PageNumber, review: &TextReview) -> Result<bool, DocumentError> {
        Ok(self.page == number && self.fingerprint == review.fingerprint()?)
    }
}

impl TextReview {
    /// Prepares an editable record for a one-based output page number.
    ///
    /// # Errors
    ///
    /// Returns the image error if the snapshot cannot be rendered for fingerprinting.
    pub fn revision(&self, page: PageNumber) -> Result<TextRevision, DocumentError> {
        Ok(TextRevision {
            page,
            fingerprint: self.fingerprint()?,
            text: self.layer.text(),
        })
    }
}
