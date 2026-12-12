//! Keep corrected words on their source view without changing other copies of the scan.

use super::{AreaIndex, DocumentError, Page};
use crate::{LocalOcr, PageNumber, TextLayer};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc};

/// A correction cannot be matched to the original word positions.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextEditError {
    /// The output view no longer matches the original reading.
    #[error("The page changed. Read the current pages again.")]
    Changed,
    /// The edited text has a different number of lines.
    #[error("Keep the original line breaks ({expected} lines).")]
    LineCount {
        /// Number of lines in the recognized layer.
        expected: usize,
    },
    /// A replacement would move text between word boxes.
    #[error("Line {line} needs {expected} words or a blank line.")]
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

/// A reading tied to the exact output view and word positions it describes.
///
/// Cloning a review shares both the image snapshot and the original reading.
/// Applying a correction changes only the chosen occurrence of that view.
#[derive(Clone)]
pub struct TextReview {
    source: Page,
    layer: Arc<TextLayer>,
}

impl LocalOcr {
    /// Captures the active output view and its text for later correction.
    ///
    /// # Errors
    ///
    /// Rendering and recognition failures leave the page unchanged.
    pub fn review(&self, page: &Page) -> Result<TextReview, DocumentError> {
        let source = page.active_view();
        let layer = match &source.correction {
            Some(layer) => Arc::clone(layer),
            None => Arc::new(self.read(source)?),
        };
        Ok(TextReview {
            source: source.clone(),
            layer,
        })
    }
}

impl TextReview {
    /// Returns the output view at the last successful read or edit.
    pub fn source(&self) -> &Page {
        &self.source
    }

    /// Returns the text with its upright word positions.
    pub fn layer(&self) -> &TextLayer {
        &self.layer
    }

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

    /// Computes a SHA-256 fingerprint of the rendered pixels, reading and word positions.
    ///
    /// The fingerprint lets another process check an edited reading before applying it.
    /// This operation reads the image and belongs on a worker when used from a GUI.
    ///
    /// # Errors
    ///
    /// Returns the image error if the snapshot can no longer be rendered.
    pub fn fingerprint(&self) -> Result<String, DocumentError> {
        let image = self.source.render()?;
        let mut hash = Sha256::new();
        hash.update(b"Scanna OCR review 1");
        hash.update(image.width().to_le_bytes());
        hash.update(image.height().to_le_bytes());
        hash.update(self.source.bits_per_channel().to_le_bytes());
        hash.update([image.color().channel_count(), self.layer.turns]);
        hash.update(image.as_bytes());
        for line in &self.layer.lines {
            hash.update((line.len() as u64).to_le_bytes());
            for word in line {
                for edge in word.bounds {
                    hash.update(edge.to_le_bytes());
                }
                hash.update((word.text.len() as u64).to_le_bytes());
                hash.update(word.text.as_bytes());
            }
        }
        Ok(hex::encode(hash.finalize()))
    }

    /// Applies edited words to one numbered output view.
    ///
    /// Use index zero for a page without numbered areas.
    /// Keep the original line breaks and word count on each line.
    /// Leave a line empty to omit all its words.
    /// Whitespace between words is normalized to a single space.
    /// A successful change updates this review and the target without editing image pixels.
    ///
    /// # Errors
    ///
    /// A stale view, invalid index or incompatible text leaves both values unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{AreaIndex, LocalOcr, Page};
    ///
    /// # fn change_number(page: &mut Page) -> Result<(), Box<dyn std::error::Error>> {
    /// let mut review = LocalOcr::new()?.review(page)?;
    /// let text = review.layer().text().replace("4287I", "42871");
    /// let area = page.areas().1;
    /// review.apply(page, area, &text)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn apply(
        &mut self,
        page: &mut Page,
        area: AreaIndex,
        text: &str,
    ) -> Result<bool, TextEditError> {
        if !page
            .output_views()
            .get(area.0)
            .is_some_and(|view| view.same_view(&self.source))
        {
            return Err(TextEditError::Changed);
        }
        if text == self.layer.text() {
            return Ok(false);
        }
        let revised = self.revised(text)?;
        if revised == *self.layer {
            return Ok(false);
        }
        let view = page.output_mut(area).ok_or(TextEditError::Changed)?;
        self.layer = Arc::new(revised);
        view.correction = Some(Arc::clone(&self.layer));
        self.source = view.clone();
        Ok(true)
    }

    fn revised(&self, text: &str) -> Result<TextLayer, TextEditError> {
        let mut layer = self.layer.as_ref().clone();
        let text = text.replace("\r\n", "\n");
        let expected = layer.lines.len();
        if text.split('\n').count() != expected {
            return Err(TextEditError::LineCount { expected });
        }
        for (index, (input, words)) in text.split('\n').zip(&mut layer.lines).enumerate() {
            let line = index + 1;
            if input.chars().any(|c| c.is_control() && c != '\t') {
                return Err(TextEditError::Control { line });
            }
            if input.trim().is_empty() {
                words.clear();
                continue;
            }
            if input.split_whitespace().count() != words.len() {
                return Err(TextEditError::WordCount {
                    line,
                    expected: words.len(),
                });
            }
            for (word, corrected) in words.iter_mut().zip(input.split_whitespace()) {
                corrected.clone_into(&mut word.text);
            }
        }
        Ok(layer)
    }
}

impl Page {
    /// Returns the correction on the active view, independent of the recognition cache.
    pub fn corrected_text(&self) -> Option<&TextLayer> {
        self.active_view().correction.as_deref()
    }

    /// Restores automatic recognition on one output view and reports whether it changed.
    pub fn clear_text_correction(&mut self, area: AreaIndex) -> bool {
        self.output_mut(area)
            .is_some_and(|view| view.correction.take().is_some())
    }

    fn output_mut(&mut self, area: AreaIndex) -> Option<&mut Self> {
        if self.areas.is_some() {
            self.area_views_mut().get_mut(area.0)
        } else {
            (area.0 == 0).then_some(self)
        }
    }

    pub(super) fn same_correction(&self, other: &Self) -> bool {
        match (&self.correction, &other.correction) {
            (None, None) => true,
            (Some(left), Some(right)) => Arc::ptr_eq(left, right) || left == right,
            _ => false,
        }
    }

    // Preserve unchanged siblings and unambiguous moves when a list of areas changes.
    pub(super) fn keep_corrections(&self, views: &mut [Self]) {
        let old = self.output_views();
        if self.areas.is_none() || old.iter().all(|view| view.correction.is_none()) {
            return;
        }
        let previous = unique_positions(old);
        let current = unique_positions(views);
        for (index, view) in views.iter_mut().enumerate() {
            if let Some(same) = old.get(index).filter(|source| source.crop == view.crop) {
                view.correction.clone_from(&same.correction);
            } else if let Some(&Some(source)) = previous.get(&view.crop)
                && current.get(&view.crop) == Some(&Some(index))
            {
                view.correction.clone_from(&old[source].correction);
            }
        }
    }
}

fn unique_positions(views: &[Page]) -> HashMap<super::PixelRegion, Option<usize>> {
    let mut positions = HashMap::with_capacity(views.len());
    for (index, view) in views.iter().enumerate() {
        positions
            .entry(view.crop)
            .and_modify(|position| *position = None)
            .or_insert(Some(index));
    }
    positions
}
