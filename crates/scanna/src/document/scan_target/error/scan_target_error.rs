/// Why a completed scan could not be placed in a document.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ScanTargetError {
    /// The requested position was missing before acquisition.
    #[error("The target is outside the document of {count} pages")]
    MissingPage {
        /// Number of pages in the original document.
        count: usize,
    },
    /// The original page moved or its content or group changed during the scan.
    #[error("The target page changed during acquisition")]
    PageChanged,
    /// No processed page remains for this edit.
    #[error("No pages remain after processing")]
    EmptyScan,
    /// A replacement would overwrite one page with several scans.
    #[error("A rescan needs one page but received {count}")]
    MultiplePages {
        /// Number of candidate replacements.
        count: usize,
    },
    /// An insertion already uses every area in the profile.
    #[error("Area selection applies only to a single-page rescan")]
    UnexpectedRegion,
    /// The requested crop does not identify one saved area.
    #[error("Choose one of the {count} scan areas for a rescan")]
    Region {
        /// Number of areas in the capture profile.
        count: usize,
    },
    /// A two-sided feeder cannot provide a single replacement face.
    #[error("Choose a flatbed or a one-sided feeder to rescan a single page")]
    Duplex,
}
