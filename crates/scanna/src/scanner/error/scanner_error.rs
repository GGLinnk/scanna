use crate::scanner::NetworkError;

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
    /// The acquisition could not start or continue. See [Self::scan_limit] for resource limits.
    #[error("Could not run scanner acquisition")]
    Start(#[source] std::io::Error),
    /// The transfer thread exited without a result.
    #[error("The scanner stopped responding or the transfer was interrupted")]
    Interrupted,
    /// A local driver has not returned after the caller stopped waiting.
    #[error("The scanner driver did not respond in time to {action}")]
    DriverBlocked {
        /// Operation still pending in the driver.
        action: &'static str,
    },
    /// A local transfer stopped after the driver stopped reporting activity.
    #[error("The scanner stopped responding. No new scan data arrived before the deadline")]
    DriverIdle,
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
    /// A private SANE lookup expired before publishing a result.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("The scanner took too long to {action}. Check the scanner and try again")]
    SaneQueryTimeout {
        /// Lookup that reached the configured deadline.
        action: &'static str,
    },
    /// The private process could not load its SANE library.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[error("Could not load the system SANE scanner library in the worker")]
    SaneWorkerLibrary(#[source] std::io::Error),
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
