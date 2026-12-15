use super::{SanePageLimit, ScannerError};
use std::io;

// Keep a typed cause in the existing transfer I/O error without changing exhaustive matches.
#[derive(Debug, thiserror::Error)]
#[error("The SANE page exceeds {} MiB. Reduce the scan area or resolution, or raise the SANE page limit", .0.mebibytes)]
struct Oversized(SanePageLimit);

impl SanePageLimit {
    pub(super) fn exceeded(self) -> ScannerError {
        ScannerError::Start(io::Error::new(io::ErrorKind::InvalidData, Oversized(self)))
    }
}

impl ScannerError {
    /// Returns the size limit exceeded by one SANE side, including errors from the isolated worker.
    ///
    /// The returned value belongs to the failing transfer even after a settings change.
    /// A timeout, malformed raster or feeder count error returns `None`.
    pub fn sane_page_limit(&self) -> Option<SanePageLimit> {
        let Self::Start(error) = self else {
            return None;
        };
        error
            .get_ref()?
            .downcast_ref::<Oversized>()
            .map(|issue| issue.0)
    }
}
