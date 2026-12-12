mod print_request;
mod queue;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod cups;
#[cfg(windows)]
mod spooler;

pub use print_request::{Orientation, PrintRequest};
pub use queue::Printer;

pub const AVAILABLE: bool = cfg!(any(windows, target_os = "linux", target_os = "macos"));

#[derive(Debug, thiserror::Error)]
pub enum PrinterError {
    #[cfg(windows)]
    #[error("Could not {action}")]
    System {
        action: &'static str,
        #[source]
        source: windows::core::Error,
    },
    #[cfg(windows)]
    #[error("The printer is no longer available for direct printing. Refresh the printer list")]
    QueueUnavailable,
    #[cfg(windows)]
    #[error("The printer rejected the requested paper orientation")]
    Orientation,
    #[cfg(windows)]
    #[error("The printer reported an invalid printable area")]
    PrintableArea,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("Could not prepare an image for printing")]
    Render(#[from] crate::document::DocumentError),
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error("Could not load the system CUPS printing library")]
    CupsLibrary(#[source] libloading::Error),
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error("Could not prepare the print job file")]
    PrintFile(#[source] std::io::Error),
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error("Could not {action} through CUPS: {reason}")]
    Cups {
        action: &'static str,
        reason: String,
    },
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    #[error("Direct printing is unavailable on this platform")]
    Unsupported,
    #[error("Add a page before printing")]
    EmptyDocument,
}

/// Lists printer queues that can take a job without an output dialog.
pub fn discover() -> Result<Vec<Printer>, PrinterError> {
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
