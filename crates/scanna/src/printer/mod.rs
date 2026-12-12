mod print_queue;
mod print_request;
mod queue;
mod queue_state;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod cups;
#[cfg(windows)]
mod spooler;

pub use print_queue::PrintQueue;
pub use print_request::{Orientation, PrintRequest};
pub use queue::Printer;
pub use queue_state::QueueState;

/// Whether the target includes a native print backend.
pub const AVAILABLE: bool = cfg!(any(windows, target_os = "linux", target_os = "macos"));

/// Print discovery, rendering and submission failures.
#[derive(Debug, thiserror::Error)]
pub enum PrinterError {
    /// A Windows spooler or graphics call failed.
    #[cfg(windows)]
    #[error("Could not {action}")]
    System {
        /// Operation that failed.
        action: &'static str,
        /// Original Windows error.
        #[source]
        source: windows::core::Error,
    },
    /// The selected queue cannot receive a direct job.
    #[cfg(windows)]
    #[error("The printer is no longer available for direct printing. Refresh the printer list")]
    QueueUnavailable,
    /// The driver rejected the requested orientation.
    #[cfg(windows)]
    #[error("The printer rejected the requested paper orientation")]
    Orientation,
    /// The device returned an invalid printable area.
    #[cfg(windows)]
    #[error("The printer reported an invalid printable area")]
    PrintableArea,
    /// Preparing a page for the printer failed.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("Could not prepare an image for printing")]
    Render(#[from] crate::document::DocumentError),
    /// The system CUPS library could not be loaded.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error("Could not load the system CUPS printing library")]
    CupsLibrary(#[source] libloading::Error),
    /// The print spool file could not be created.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error("Could not prepare the print job file")]
    PrintFile(#[source] std::io::Error),
    /// A CUPS operation failed.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error("Could not {action} through CUPS: {reason}")]
    Cups {
        /// Native operation that failed.
        action: &'static str,
        /// Explanation returned by the platform.
        reason: String,
    },
    /// This target lacks a native backend.
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    #[error("Direct printing is unavailable on this platform")]
    Unsupported,
    /// The print job contains no pages.
    #[error("Add a page before printing")]
    EmptyDocument,
}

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
    if request.pages.is_empty() {
        return Err(PrinterError::EmptyDocument);
    }
    #[cfg(windows)]
    return spooler::submit(request);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return cups::submit(request);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    Err(PrinterError::Unsupported)
}
