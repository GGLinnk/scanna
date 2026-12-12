mod acquisition;
mod airscan;
pub use airscan::{NetworkError, discover_airscan};
mod controls;
mod device;
mod source;

#[cfg(target_os = "macos")]
mod image_capture;
#[cfg(target_os = "linux")]
mod sane;
#[cfg(windows)]
mod wia;

use std::sync::{Arc, atomic::AtomicBool};

pub use acquisition::{Acquisition, ScanFrame, ScanPreview, ScanRequest};
pub use controls::{Control, Values, color_label};
pub use device::Scanner;
pub use source::Source;

pub const AVAILABLE: bool = cfg!(any(windows, target_os = "linux", target_os = "macos"));

#[derive(Debug, thiserror::Error)]
pub enum ScannerError {
    #[error("AirScan operation failed")]
    Network(#[from] NetworkError),
    #[cfg(any(windows, target_os = "macos"))]
    #[error("Could not prepare temporary storage for the scan")]
    TemporaryStorage(#[source] std::io::Error),
    #[cfg(windows)]
    #[error("Could not initialize Windows scanner access")]
    Initialize(#[source] windows::core::Error),
    #[cfg(windows)]
    #[error("Could not open Windows Image Acquisition")]
    Open(#[source] windows::core::Error),
    #[cfg(windows)]
    #[error("Could not {action}")]
    Driver {
        action: &'static str,
        #[source]
        source: windows::core::Error,
    },
    #[error("That scan source is no longer available. Refresh the scanner list")]
    SourceMissing,
    #[error("The document feeder is empty")]
    FeederEmpty,
    #[error("The scanner returned no complete pages")]
    EmptyScan,
    #[cfg(target_os = "linux")]
    #[error("Could not load the system SANE scanner library")]
    SaneLibrary(#[source] libloading::Error),
    #[cfg(target_os = "linux")]
    #[error("Could not {action} through SANE (status {status})")]
    Sane { action: &'static str, status: i32 },
    #[cfg(target_os = "linux")]
    #[error("The scanner returned an invalid or unsupported raster")]
    Raster,
    #[cfg(target_os = "linux")]
    #[error("Could not store a scanned page")]
    Snapshot(#[from] crate::document::DocumentError),
    #[cfg(target_os = "macos")]
    #[error("Could not {action} through Image Capture: {reason}")]
    ImageCapture {
        action: &'static str,
        reason: String,
    },
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    #[error("Direct scanner acquisition is unavailable on this platform")]
    Unsupported,
}

/// Discovers scanners without opening an operating-system window.
pub fn discover() -> Result<Vec<Scanner>, ScannerError> {
    #[cfg(windows)]
    return wia::discover();
    #[cfg(target_os = "linux")]
    return sane::discover();
    #[cfg(target_os = "macos")]
    return image_capture::discover();
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    Err(ScannerError::Unsupported)
}

/// Reads the available sources and controls from one scanner.
pub fn sources(scanner: &Scanner) -> Result<Vec<Source>, ScannerError> {
    if let Some(base) = scanner.id.strip_prefix(airscan::PREFIX) {
        return airscan::sources(base);
    }
    #[cfg(windows)]
    return wia::sources(scanner);
    #[cfg(target_os = "linux")]
    return sane::sources(scanner);
    #[cfg(target_os = "macos")]
    return image_capture::sources(scanner);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = scanner;
        Err(ScannerError::Unsupported)
    }
}

/// Transfers images directly from the selected scanner source.
pub fn acquire(
    request: ScanRequest,
    cancel: Arc<AtomicBool>,
    preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    if let Some(base) = request.scanner_id.strip_prefix(airscan::PREFIX) {
        return airscan::acquire(base, &request, &cancel, &preview);
    }
    #[cfg(windows)]
    return wia::acquire(request, cancel, preview);
    #[cfg(target_os = "linux")]
    return sane::acquire(request, &cancel, preview);
    #[cfg(target_os = "macos")]
    return image_capture::acquire(request, &cancel, preview);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (request, cancel, preview);
        Err(ScannerError::Unsupported)
    }
}
