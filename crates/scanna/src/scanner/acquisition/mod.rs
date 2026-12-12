pub(super) mod preview;
mod request;

pub use preview::{ScanFrame, ScanPreview};
pub use request::ScanRequest;

use crate::document::ImportBatch;

use super::ScannerError;

pub struct Acquisition {
    pub batch: ImportBatch,
    pub issue: Option<ScannerError>,
    pub canceled: bool,
}
