use crate::document::{ImportBatch, Page};
use std::ops::ControlFlow;

use super::{ScanPreview, ScannerError};

/// The final state of one acquisition, including any recoverable pages.
#[derive(Default)]
pub struct Acquisition {
    /// Completed pages and individual decoding failures.
    pub batch: ImportBatch,
    /// A device error reported after the transfer started.
    pub issue: Option<ScannerError>,
    /// Whether the transfer stopped in response to cancellation.
    pub canceled: bool,
}

impl Acquisition {
    /// Removes blank backs from a complete, front-first duplex batch.
    ///
    /// Call once after a duplex acquisition, before framing or filtering pages.
    /// Returns the number of skipped sides without changing callback counts.
    /// A second pass never reinterprets a retained front as a back.
    /// Canceled, failed and incomplete transfers keep every received side.
    pub fn skip_blank_backs(&mut self) -> usize {
        let pages = &mut self.batch.pages;
        if self.canceled
            || self.issue.is_some()
            || !self.batch.failures.is_empty()
            || !pages.len().is_multiple_of(crate::document::DUPLEX_SIDES)
        {
            return 0;
        }
        if !pages.iter().any(|page| page.sheet_side().is_some()) {
            for (index, page) in pages.iter_mut().enumerate() {
                page.set_sheet_side(crate::SheetSide::at(index));
            }
        }
        let count = pages.len();
        pages.retain(|page| {
            page.sheet_side() != Some(crate::SheetSide::Back) || !page.source_is_blank()
        });
        count - pages.len()
    }

    /// Retains completed physical pages when a transfer worker exits without a result.
    ///
    /// Pass only snapshots reported by [`ScanPreview::on_page`] for this transfer.
    /// A preview frame cannot substitute for a completed scan.
    /// A recovered acquisition carries [`ScannerError::Interrupted`] in [`Self::issue`].
    ///
    /// # Errors
    ///
    /// Returns [`ScannerError::Interrupted`] when no pages were delivered.
    pub fn interrupted(pages: Vec<Page>, canceled: bool) -> Result<Self, ScannerError> {
        if pages.is_empty() {
            return Err(ScannerError::Interrupted);
        }
        Ok(Self {
            batch: ImportBatch {
                pages,
                ..Default::default()
            },
            issue: Some(ScannerError::Interrupted),
            canceled,
        })
    }

    pub(in crate::scanner) fn accept_local(
        &mut self,
        page: Result<Page, ScannerError>,
        preview: &ScanPreview,
    ) -> ControlFlow<()> {
        match page {
            Ok(mut page) => {
                preview.update(|| Some((page.preview(), page.dimensions())));
                preview.completed(self.batch.pages.len(), &mut page);
                self.batch.pages.push(page);
                ControlFlow::Continue(())
            }
            Err(error) => {
                self.issue = Some(error);
                ControlFlow::Break(())
            }
        }
    }

    pub(in crate::scanner) fn finish_local(mut self, canceled: bool) -> Result<Self, ScannerError> {
        if self.batch.pages.is_empty()
            && let Some(error) = self.issue.take()
        {
            return Err(error);
        }
        self.canceled = canceled;
        Ok(self)
    }
}
