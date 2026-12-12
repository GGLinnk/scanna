mod area;
pub use area::ScanArea;
pub(super) mod preview;
mod request;
mod task;
pub(super) use task::Reservation;
pub use task::ScanTask;

pub use preview::{ScanFrame, ScanPreview};
pub use request::ScanRequest;

use crate::document::ImportBatch;

use super::ScannerError;

/// The final state of one acquisition, including any recoverable pages.
pub struct Acquisition {
    /// Completed pages and individual decoding failures.
    pub batch: ImportBatch,
    /// A device error reported after the transfer started.
    pub issue: Option<ScannerError>,
    /// Whether the transfer stopped in response to cancellation.
    pub canceled: bool,
}
