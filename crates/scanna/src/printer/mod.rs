mod error;
pub use error::PrinterError;
mod print_page;
mod print_preview;
mod print_queue;
mod print_request;
mod recovery;
pub use recovery::recover;
mod queue;
mod queue_state;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod cups;
#[cfg(windows)]
mod spooler;

pub use print_page::PrintPage;
pub use print_preview::PrintPreview;
pub use print_queue::PrintQueue;
pub use print_request::{Orientation, PrintRequest};
pub use queue::Printer;
pub use queue_state::QueueState;

/// Whether the target includes a native print backend.
pub const AVAILABLE: bool = cfg!(any(windows, target_os = "linux", target_os = "macos"));

/// Lists direct printer names and default preferences without an output dialog.
///
/// Use [queues] to also inspect status and outstanding jobs.
///
/// # Errors
///
/// Returns an error when the system print service cannot enumerate queues.
pub fn discover() -> Result<Vec<Printer>, PrinterError> {
    Ok(queues()?.into_iter().map(|queue| queue.printer).collect())
}

/// Reads a snapshot of direct print queues from the system print service.
///
/// A reported condition can change between discovery and submission.
/// Refresh this list before a new print request.
///
/// # Errors
///
/// Returns an error when printer discovery is unavailable or fails.
pub fn queues() -> Result<Vec<PrintQueue>, PrinterError> {
    #[cfg(windows)]
    return spooler::discover();
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return cups::discover();
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    Err(PrinterError::Unsupported)
}

/// Queues a document on the selected printer and returns the spooler's job number.
pub fn submit(request: PrintRequest) -> Result<i32, PrinterError> {
    request.submit()
}
