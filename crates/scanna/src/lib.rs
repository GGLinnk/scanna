//! Local acquisition, page editing, export and printing without a window system.
//!
//! # Examples
//!
//! ```
//! use scanna::{Document, Page};
//!
//! let mut document = Document::default();
//! document.append(vec![Page::from_image(image::DynamicImage::new_rgb8(24, 12), "Cover".into())?]);
//! document.rotate(true);
//! assert_eq!(document.page().unwrap().dimensions(), [12, 24]);
//! # Ok::<(), scanna::DocumentError>(())
//! ```

/// Immutable image snapshots, editable pages and atomic exports.
pub mod document;
mod filesystem;
/// Trusted local ONNX image models.
pub mod inference;
pub use inference::{
    ImageInput, ImageModel, InferenceError, Layout, ModelWorker, Normalization, TensorSummary,
    WorkerError,
};
/// Native Windows distribution with package identity.
#[cfg(windows)]
pub mod package;
#[cfg(windows)]
mod windows_runtime;
#[cfg(windows)]
pub use package::{PackageError, windows_package};
/// Native print queues and job submission.
pub mod printer;
/// Device discovery, capabilities and cancellable transfers.
pub mod scanner;
/// Shared capture profiles, sequential scanning and output automation.
pub mod workflow;
pub use workflow::{
    BatchFailure, BatchOptions, CaptureGroup, ModelError, ModelInfo, ModelInput, ModelServer,
    ModelService, NamingModel, OutputPlan, PageCopies, PageCopyTask, ProfileError, ProfileStore,
    ScanProfile, ScanSeries, Suggestion, TemplateError,
};

pub use document::{
    AreaIndex, ChannelHistogram, Cleanup, ColorProfile, ContactSheet, Document, DocumentError,
    ExportFormat, ExportSettings, ExportTarget, Film, GroupAssignment, GroupAssignmentError,
    GroupName, GroupTarget, GroupTargetChanged, ImageHistogram, ImportBatch, Levels, LocalOcr,
    OcrPack, OcrProvider, Page, PageMove, PageNumber, PageOrientation, PageRotation, PageSelection,
    PageSelectionError, PageTurn, PaperFormat, Recognition, Reduction, Resize, ScanTarget,
    ScanTargetError, SheetSide, SystemOcr, TextEditError, TextLayer, TextReview, TextRevision,
    Tone, Word,
};
pub use printer::{
    Orientation, PrintPage, PrintPreview, PrintQueue, PrintRequest, Printer, PrinterError,
    QueueState,
};
pub use scanner::{
    Acquisition, AirScanTimeouts, DuplexBack, Maintenance, PageLimitExceeded, PageLimits, ScanArea,
    ScanHandle, ScanLimitExceeded, ScanLimits, ScanPreview, ScanRequest, ScanReview, ScanTask,
    ScanWaitError, Scanner, ScannerError, Source, StreamedAcquisition,
};
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub use scanner::{DriverTimeouts, SanePageLimit, SaneWorker, stuck_driver_threads};
