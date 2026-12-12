mod area;
pub use area::ScanArea;
mod handle;
pub use handle::ScanHandle;
pub(super) mod preview;
mod request;
mod task;
pub(super) use task::Reservation;
pub use task::ScanTask;

pub use preview::{ScanFrame, ScanPreview};
pub use request::ScanRequest;

use crate::document::{ImportBatch, Page};
use std::ops::ControlFlow;

use super::ScannerError;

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

    pub(super) fn accept_local(
        &mut self,
        page: Result<Page, ScannerError>,
        preview: &ScanPreview,
    ) -> ControlFlow<()> {
        match page {
            Ok(page) => {
                preview.update(|| Some((page.preview(), page.dimensions())));
                preview.completed(&page);
                self.batch.pages.push(page);
                ControlFlow::Continue(())
            }
            Err(error) => {
                self.issue = Some(error);
                ControlFlow::Break(())
            }
        }
    }

    pub(super) fn finish_local(mut self, canceled: bool) -> Result<Self, ScannerError> {
        if self.batch.pages.is_empty()
            && let Some(error) = self.issue.take()
        {
            return Err(error);
        }
        self.canceled = canceled;
        Ok(self)
    }
}
