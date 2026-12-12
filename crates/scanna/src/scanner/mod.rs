mod acquisition;
mod airscan;
pub use airscan::{NetworkError, discover_airscan};
mod controls;
mod defaults;
mod device;
mod file;
mod maintenance;
pub use maintenance::Maintenance;
mod sample;
mod source;

#[cfg(target_os = "macos")]
mod image_capture;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod sane;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub use sane::SaneWorker;
#[cfg(windows)]
mod wia;

use std::sync::{Arc, atomic::AtomicBool};

pub use acquisition::{Acquisition, ScanArea, ScanFrame, ScanPreview, ScanRequest, ScanTask};
pub use controls::{Control, Values, color_label};
pub use device::Scanner;
pub use source::Source;

/// Whether a native acquisition backend exists for this target.
pub const AVAILABLE: bool = cfg!(any(windows, target_os = "linux", target_os = "macos"));

/// Discovery, negotiation and transfer failures.
#[derive(Debug, thiserror::Error)]
pub enum ScannerError {
    /// A local image source is unavailable or has an invalid URL.
    #[error("Choose an existing local image using an absolute file path")]
    FileSource,
    /// A physical scan rectangle is invalid or cannot be represented by this source.
    #[error("The requested scan area is outside the source or unsupported at this resolution")]
    Area,
    /// An acquisition limit would split a sheet or target a non-feeder source.
    #[error("Choose a positive feeder page limit and an even count for duplex")]
    PageLimit,
    /// The driver continued feeding after the requested boundary.
    #[error("The scanner exceeded the page limit. All completed pages were kept")]
    Overrun,
    /// A two-sided feeder reported an unmatched side.
    #[error("A duplex sheet is missing one side. Check page order before continuing")]
    IncompleteDuplex,
    /// A transfer already owns this device.
    #[error("The scanner is busy")]
    Busy,
    /// The operating system could not run the acquisition thread or driver process.
    #[error("Could not run scanner acquisition")]
    Start(#[source] std::io::Error),
    /// The transfer thread exited without a result.
    #[error("The scanner stopped responding or the transfer was interrupted")]
    Interrupted,
    /// A driverless discovery or transfer operation failed.
    #[error("AirScan operation failed")]
    Network(#[from] NetworkError),
    /// The driver could not stage a scanned page.
    #[cfg(any(windows, target_os = "macos"))]
    #[error("Could not prepare temporary storage for the scan")]
    TemporaryStorage(#[source] std::io::Error),
    /// COM could not initialize for this thread.
    #[cfg(windows)]
    #[error("Could not initialize Windows scanner access")]
    Initialize(#[source] windows::core::Error),
    /// Windows Image Acquisition could not start.
    #[cfg(windows)]
    #[error("Could not open Windows Image Acquisition")]
    Open(#[source] windows::core::Error),
    /// A Windows Image Acquisition operation failed.
    #[cfg(windows)]
    #[error("Could not {action}")]
    Driver {
        /// Driver operation that failed.
        action: &'static str,
        /// Underlying Windows error.
        #[source]
        source: windows::core::Error,
    },
    /// The backend does not currently advertise the requested maintenance action.
    #[error("The scanner does not currently offer {0}")]
    MaintenanceUnavailable(&'static str),
    /// The selected source disappeared or cannot supply the requested mode.
    #[error("That scan source is no longer available. Refresh the scanner list")]
    SourceMissing,
    /// The document feeder reported an empty tray.
    #[error("The document feeder is empty")]
    FeederEmpty,
    /// The transfer ended without a complete page.
    #[error("The scanner returned no complete pages")]
    EmptyScan,
    /// Windows requires an explicit path to a trusted SANE library.
    #[cfg(windows)]
    #[error("Set SCANNA_SANE_LIBRARY to the absolute path of a trusted local SANE DLL")]
    SanePath,
    /// The optional Windows backend can crash during diagnostic initialization.
    #[cfg(windows)]
    #[error("Unset SANE_DEBUG_* variables before using SANE on Windows")]
    SaneDebug,
    /// The system SANE library could not be loaded.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("Could not load the system SANE scanner library")]
    SaneLibrary(#[source] libloading::Error),
    /// The SANE backend returned an error.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("Could not {action} through SANE (status {status})")]
    Sane {
        /// Operation that failed.
        action: &'static str,
        /// SANE status code returned by the backend.
        status: i32,
    },
    /// The SANE raster format is invalid or unsupported.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("The scanner returned an invalid or unsupported raster")]
    Raster,
    /// Staging a decoded raster failed.
    #[error("Could not store a scanned page")]
    Snapshot(#[from] crate::document::DocumentError),
    /// Image Capture reported a failure.
    #[cfg(target_os = "macos")]
    #[error("Could not {action} through Image Capture: {reason}")]
    ImageCapture {
        /// Native operation that failed.
        action: &'static str,
        /// Explanation returned by the platform.
        reason: String,
    },
    /// This target lacks a native backend.
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    #[error("Direct scanner acquisition is unavailable on this platform")]
    Unsupported,
}

/// Discovers scanners without opening an operating-system window.
pub fn discover() -> Result<Vec<Scanner>, ScannerError> {
    #[cfg(target_os = "linux")]
    return sane::discover();
    #[cfg(any(windows, target_os = "macos"))]
    {
        #[cfg(windows)]
        let primary = wia::discover();
        #[cfg(target_os = "macos")]
        let primary = image_capture::discover();
        if !sane::installed() {
            return primary;
        }
        merge_devices(primary, sane::discover())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    Err(ScannerError::Unsupported)
}

#[cfg(any(windows, target_os = "macos"))]
fn merge_devices(
    primary: Result<Vec<Scanner>, ScannerError>,
    optional: Result<Vec<Scanner>, ScannerError>,
) -> Result<Vec<Scanner>, ScannerError> {
    // Failure in one backend must not hide working devices from the other.
    match (primary, optional) {
        (Ok(devices), Err(_)) if !devices.is_empty() => Ok(devices),
        (_, Err(error)) => Err(error),
        (Err(error), Ok(extra)) if extra.is_empty() => Err(error),
        (devices, Ok(extra)) => {
            let mut devices = devices.unwrap_or_default();
            devices.extend(extra.into_iter().map(|device| Scanner {
                id: format!("{}{}", sane::PREFIX, device.id),
                label: format!("{} · SANE", device.label),
            }));
            Ok(devices)
        }
    }
}

/// Reads the available sources and controls from one scanner.
pub fn sources(scanner: &Scanner) -> Result<Vec<Source>, ScannerError> {
    if scanner.id.starts_with(file::PREFIX) {
        return file::sources(&scanner.id);
    }
    if scanner.id == sample::ID {
        return Ok(sample::sources());
    }
    if let Some(base) = scanner.id.strip_prefix(airscan::PREFIX) {
        return airscan::sources(base);
    }
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(id) = scanner.id.strip_prefix(sane::PREFIX) {
        return sane::sources(&Scanner {
            id: id.to_owned(),
            label: scanner.label.clone(),
        });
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
    if !request.valid_limit() {
        return Err(ScannerError::PageLimit);
    }
    let limit = request.page_limit;
    let duplex = request.feeder_duplex == Some(true);
    let mut result = transfer(request, cancel, preview)?;
    if !result.canceled && result.issue.is_none() && result.batch.failures.is_empty() {
        let captured = result.batch.pages.len();
        if limit.is_some_and(|count| captured > count as usize) {
            result.issue = Some(ScannerError::Overrun);
        } else if duplex && !captured.is_multiple_of(2) {
            result.issue = Some(ScannerError::IncompleteDuplex);
        }
    }
    Ok(result)
}

fn transfer(
    request: ScanRequest,
    cancel: Arc<AtomicBool>,
    preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    if request.area.is_some_and(|area| !area.valid()) {
        return Err(ScannerError::Area);
    }
    if request.scanner_id.starts_with(file::PREFIX) {
        return file::acquire(&request, &cancel, &preview);
    }
    if request.scanner_id == sample::ID {
        return sample::acquire(&request, &cancel, &preview);
    }
    let _reservation = acquisition::Reservation::claim(&request.scanner_id)?;
    if let Some(base) = request.scanner_id.strip_prefix(airscan::PREFIX) {
        return airscan::acquire(base, &request, &cancel, &preview);
    }
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(id) = request.scanner_id.strip_prefix(sane::PREFIX) {
        return sane::acquire(
            ScanRequest {
                scanner_id: id.to_owned(),
                ..request
            },
            &cancel,
            preview,
        );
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

#[cfg(all(test, any(windows, target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn discovery_keeps_usable_devices_and_distinguishes_backend_ids() {
        let devices = || {
            vec![Scanner {
                id: "1".into(),
                label: "Flatbed".into(),
            }]
        };
        let all = merge_devices(Ok(devices()), Ok(devices())).unwrap();
        assert_eq!(all[0].id, "1");
        assert_eq!(all[1].id, "sane+1");
        assert_eq!(all[1].label, "Flatbed · SANE");
        let primary = merge_devices(Ok(devices()), Err(ScannerError::Busy)).unwrap();
        assert_eq!(primary[0].id, "1");
        let optional = merge_devices(Err(ScannerError::Busy), Ok(devices())).unwrap();
        assert_eq!(optional[0].id, "sane+1");
        assert!(merge_devices(Err(ScannerError::Busy), Ok(Vec::new())).is_err());
        assert!(merge_devices(Ok(Vec::new()), Err(ScannerError::Busy)).is_err());
    }
}
