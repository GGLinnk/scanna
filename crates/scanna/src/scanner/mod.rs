mod acquisition;
mod airscan;
pub use airscan::{AirScanModeMismatch, AirScanTimeouts, NetworkError, discover_airscan};
mod controls;
mod defaults;
mod device;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod driver;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub use driver::{DriverTimeouts, stuck_driver_threads};
mod error;
pub use error::{ScanWaitError, ScannerError};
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
pub use sane::{SanePageLimit, SaneWorker};
#[cfg(windows)]
mod wia;

use std::sync::{Arc, atomic::AtomicBool};

pub(crate) use acquisition::transfer_pages;
pub use acquisition::{
    Acquisition, DuplexBack, PageLimitExceeded, PageLimits, ScanArea, ScanFrame, ScanHandle,
    ScanLimitExceeded, ScanLimits, ScanPreview, ScanRequest, ScanReview, ScanTask,
    StreamedAcquisition, acquire_with_pages,
};
pub use controls::{Control, Values, color_label};
pub use defaults::{AIRSCAN_GRAY16, AIRSCAN_RGB48};
pub use device::Scanner;
pub use source::Source;

/// Whether a native acquisition backend exists for this target.
pub const AVAILABLE: bool = cfg!(any(windows, target_os = "linux", target_os = "macos"));

/// Discovers scanners without opening an operating-system window.
pub fn discover() -> Result<Vec<Scanner>, ScannerError> {
    #[cfg(target_os = "linux")]
    return driver::query(
        "list SANE scanners",
        DriverTimeouts::current().query,
        |_| sane::discover(),
    );
    #[cfg(any(windows, target_os = "macos"))]
    {
        #[cfg(windows)]
        let primary = driver::query("list WIA scanners", DriverTimeouts::current().query, |_| {
            wia::discover()
        });
        #[cfg(target_os = "macos")]
        let primary = image_capture::discover();
        if !sane::installed() {
            return primary;
        }
        merge_devices(
            primary,
            driver::query(
                "list SANE scanners",
                DriverTimeouts::current().query,
                |_| sane::discover(),
            ),
        )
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
        return query_sources(scanner, id, sane::sources);
    }
    #[cfg(windows)]
    return query_sources(scanner, &scanner.id, wia::sources);
    #[cfg(target_os = "linux")]
    return query_sources(scanner, &scanner.id, sane::sources);
    #[cfg(target_os = "macos")]
    return image_capture::sources(scanner);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = scanner;
        Err(ScannerError::Unsupported)
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn query_sources(
    scanner: &Scanner,
    id: &str,
    read: fn(&Scanner) -> Result<Vec<Source>, ScannerError>,
) -> Result<Vec<Source>, ScannerError> {
    let reservation = acquisition::Reservation::claim(&scanner.id)?;
    let device = Scanner {
        id: id.to_owned(),
        label: scanner.label.clone(),
    };
    driver::query(
        "read the scan sources",
        DriverTimeouts::current().query,
        move |_| {
            let _reservation = reservation;
            read(&device)
        },
    )
}

/// Transfers images directly from the selected scanner source.
///
/// Each call starts a new [ScanLimits] count and snapshots [PageLimits].
/// Inspect [ScannerError::scan_limit] and [ScannerError::page_size_limit] on failure.
/// Duplex jobs record the [crate::SheetSide] before publishing each completed page.
pub fn acquire(
    request: ScanRequest,
    cancel: Arc<AtomicBool>,
    mut preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    if !request.valid_limit() {
        return Err(ScannerError::PageLimit);
    }
    preview.begin_transfer();
    let limit = request.page_limit;
    let duplex = request.feeder_duplex == Some(true);
    preview.duplex_back =
        (duplex && !request.preview).then(|| preview.duplex_back.unwrap_or_default());
    let mut result = transfer(request, cancel, preview.clone())?;
    if !result.canceled && result.issue.is_none() && result.batch.failures.is_empty() {
        let captured = preview.received(&result.batch);
        if limit.is_some_and(|count| captured > count as usize) {
            result.issue = Some(ScannerError::Overrun);
        } else if duplex && !captured.is_multiple_of(crate::document::DUPLEX_SIDES) {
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
    request.area_pixels()?;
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
            _reservation,
            ScanRequest {
                scanner_id: id.to_owned(),
                ..request
            },
            &cancel,
            preview,
        );
    }
    #[cfg(windows)]
    return driver::acquire(_reservation, &cancel, preview, move |stop, events| {
        wia::acquire(request, stop, events)
    });
    #[cfg(target_os = "linux")]
    return sane::acquire(_reservation, request, &cancel, preview);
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
