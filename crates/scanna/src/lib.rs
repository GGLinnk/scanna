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
/// Native print queues and job submission.
pub mod printer;
/// Device discovery, capabilities and cancellable transfers.
pub mod scanner;

pub use document::{Document, DocumentError, ExportFormat, ImportBatch, Page, PaperFormat};
pub use printer::{Orientation, PrintRequest, Printer, PrinterError};
pub use scanner::{Acquisition, ScanPreview, ScanRequest, Scanner, ScannerError, Source};
