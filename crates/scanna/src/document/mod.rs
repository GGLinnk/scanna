pub(crate) const DUPLEX_SIDES: usize = 2;

mod batch;
mod contact;
pub use contact::ContactSheet;
mod crop;
pub(crate) mod decode;
mod error;
mod export;
mod glyph;
mod group_assignment;
pub use group_assignment::GroupAssignment;
mod group_name;
pub use group_name::GroupName;
mod group_target;
pub use group_target::{GroupTarget, GroupTargetChanged};
mod ocr;
pub(crate) use ocr::ModelPair;
pub use ocr::{LocalOcr, OcrPack, OcrProvider, Recognition, SystemOcr, TextLayer, Word};
mod page;
mod paper;
mod pixels;
pub(crate) mod processing;
pub(crate) mod program;
pub use processing::{
    ChannelHistogram, Cleanup, ColorProfile, Film, ImageHistogram, Levels, Reduction, Resize, Tone,
};
mod scan_target;
pub use scan_target::{ScanTarget, ScanTargetError};
mod selection;
pub use selection::{
    PageMove, PageNumber, PageRotation, PageSelection, PageSelectionError, PageTurn,
};
mod session;
#[cfg(test)]
mod tests;

pub use batch::ImportBatch;
pub use error::{DocumentError, GroupAssignmentError};
pub use export::{ExportFormat, ExportSettings, ExportTarget};
pub use page::{
    AreaIndex, Page, PageOrientation, SheetSide, TextEditError, TextReview, TextRevision,
};
pub(crate) use paper::MILLIMETERS_PER_INCH;
pub use paper::PaperFormat;
pub(crate) use pixels::over_white;
pub use session::Document;
