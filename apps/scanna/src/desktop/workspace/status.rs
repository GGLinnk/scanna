mod defaults;
mod export;
use defaults::READER_GUIDANCE;
use scanna::{DocumentError, ScannerError};
use std::error::Error;

#[derive(Clone, Default)]
pub(in crate::desktop) struct Status {
    pub(in crate::desktop) text: String,
    pub(in crate::desktop) saved_title: Option<&'static str>,
    pub(in crate::desktop) details: Vec<String>,
    pub(in crate::desktop) files: std::sync::Arc<[std::path::PathBuf]>,
    pub(in crate::desktop) destination: Option<std::path::PathBuf>,
    pub(in crate::desktop) guidance: &'static str,
    pub(in crate::desktop) success: bool,
}

impl Status {
    pub(super) fn invalid_profile(profile: &scanna::ScanProfile) -> Self {
        let output = &profile.output;
        if let Err(error) = output.validate_template() {
            let mut status = Self::failure("Check the filename template.", &error);
            status.guidance = "Open Profiles and devices, then Output to correct the filename.";
            status
        } else if output.needs_directory() {
            Self {
                guidance: "Open Profiles and devices, then Output to choose a folder.",
                details: vec!["Automatic saving requires an output folder.".into()],
                ..Self::message("Choose an output folder.")
            }
        } else {
            Self::message("Check the scan settings before starting.")
        }
    }

    pub(in crate::desktop) fn message(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub(in crate::desktop) fn quantity(count: usize, noun: &str) -> String {
        let suffix = if count == 1 { "" } else { "s" };
        format!("{count} {noun}{suffix}")
    }

    pub(super) fn success(text: impl Into<String>) -> Self {
        Self {
            success: true,
            ..Self::message(text)
        }
    }

    pub(in crate::desktop) fn failure(text: impl Into<String>, error: &dyn Error) -> Self {
        Self {
            text: text.into(),
            details: vec![describe_error(error)],
            ..Self::default()
        }
    }

    pub(in crate::desktop) fn scan_progress(scan: &scanna::ScanHandle, operation: &str) -> String {
        let label = if scan.cancellation_requested() {
            "Stopping scan"
        } else {
            operation
        };
        match scan.received() {
            0 => label.to_owned(),
            count => format!("{label}  ·  {} received", Self::quantity(count, "side")),
        }
    }

    pub(in crate::desktop) fn series_progress(
        series: &scanna::ScanSeries,
        limit: Option<std::num::NonZeroU32>,
    ) -> String {
        let scans = series.captures();
        let singular = limit.map_or(scans == 1, |total| total.get() == 1);
        let unit = match (series.batches().is_some(), singular) {
            (true, true) => "batch",
            (true, false) => "batches",
            (false, true) => "scan",
            (false, false) => "scans",
        };
        let progress = match limit {
            Some(total) => format!("{scans} of {total}"),
            None => scans.to_string(),
        };
        let pages = Self::quantity(series.completed(), "page");
        format!("{progress} {unit}  ·  {pages} kept")
    }

    pub(super) fn scan_summary(summary: &str, retained: usize, series: Option<usize>) -> String {
        let pages = Self::quantity(retained, "page");
        match series {
            Some(total) if total > retained && retained > 0 => {
                format!("Kept {pages} from this scan · {total} in series. {summary}")
            }
            Some(total) if total > 0 => format!(
                "Kept {} in series. {summary}",
                Self::quantity(total, "page")
            ),
            _ if retained > 0 => format!("Kept {pages}. {summary}"),
            _ => summary.to_owned(),
        }
    }

    pub(in crate::desktop) fn scan_failure(
        error: &ScannerError,
        retained: usize,
        feeder_duplex: Option<bool>,
        series: Option<usize>,
    ) -> Self {
        let summary = match error {
            ScannerError::Network(network) if network.is_timeout() => {
                "AirScan timed out.".to_owned()
            }
            ScannerError::Network(network) if network.mode_mismatch().is_some() => {
                "Unexpected scan format.".to_owned()
            }
            ScannerError::Area => "Scan area unavailable.".to_owned(),
            ScannerError::Interrupted => "Scan interrupted.".to_owned(),
            ScannerError::DriverBlocked { .. } => "Driver did not stop.".to_owned(),
            ScannerError::DriverIdle => "Scanner timed out.".to_owned(),
            error if error.page_size_limit().is_some() => "Page too large.".to_owned(),
            error if error.scan_limit().is_some() => "Scan limit reached.".to_owned(),
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            error if error.sane_page_limit().is_some() => "SANE page too large.".to_owned(),
            ScannerError::IncompleteDuplex => "Missing a side of a sheet.".to_owned(),
            ScannerError::Overrun => "Scanner exceeded the page limit.".to_owned(),
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            ScannerError::Raster => "Incomplete or unsupported scan data.".to_owned(),
            _ => error.to_string(),
        };
        let text = Self::scan_summary(&summary, retained, series);
        let mut status = Self::failure(text, error);
        status.guidance = match error {
            ScannerError::FeederEmpty => "Load the feeder and start a new scan.",
            ScannerError::Busy => "Wait for the other scan to finish and try again.",
            ScannerError::DriverBlocked { .. } => {
                "Save your pages. Wait for the driver to return before using this scanner."
            }
            ScannerError::DriverIdle if feeder_duplex.is_none() => {
                "Check the scanner and the last page before starting another scan."
            }
            ScannerError::Network(network) if network.is_timeout() => {
                "Check the last sheet. Review AirScan wait times in Profiles and devices."
            }
            ScannerError::Network(network) if network.mode_mismatch().is_some() => {
                "Check the received pages and choose a supported color mode."
            }
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            error if error.sane_page_limit().is_some() => {
                "Check the last sheet. Lower the resolution or adjust the SANE limit in Profiles and devices."
            }
            error if error.page_size_limit().is_some() => {
                "Check the last sheet. Lower the resolution or edit Page limits in Profiles and devices."
            }
            error if error.scan_limit().is_some() => {
                "Check the last sheet. Use a smaller batch or edit Scan limits in Profiles and devices."
            }
            ScannerError::Area => "Choose a smaller scan area or reduce the resolution.",
            ScannerError::PageLimit => "Use an even page limit for two-sided scans.",
            ScannerError::FileSource => "Choose a readable image in Tools > Use image as scanner.",
            ScannerError::IncompleteDuplex => defaults::DUPLEX_GUIDANCE,
            ScannerError::SourceMissing => "Refresh the scanner list and choose a source.",
            ScannerError::Overrun => "Check the page order and the device page limit.",
            _ => match feeder_duplex {
                Some(true) => defaults::DUPLEX_GUIDANCE,
                Some(false) => defaults::FEEDER_GUIDANCE,
                None => "Check the scan settings and the source before scanning again.",
            },
        };
        status
    }

    pub(super) fn export_failure(summary: &str, error: &DocumentError, open_pages: usize) -> Self {
        let mut status = Self::failure(summary, error);
        if matches!(error, DocumentError::AfterSave { .. }) {
            status.guidance =
                "Check the saved file and the program in Profiles and devices > Automation.";
            return status;
        }
        if open_pages > 0 {
            let count = Self::quantity(open_pages, "page");
            status.text.push_str(&format!(" {count} still open."));
        }
        status.guidance = match error {
            DocumentError::RecognitionUnavailable
            | DocumentError::ExternalReader(_)
            | DocumentError::InvalidPack
            | DocumentError::ModelStorage(_)
            | DocumentError::Recognition(_)
            | DocumentError::RecognitionInput(_)
            | DocumentError::Model(_) => READER_GUIDANCE,
            #[cfg(windows)]
            DocumentError::WindowsOcr(_)
            | DocumentError::OcrPackageRequired
            | DocumentError::OcrLanguage(_) => READER_GUIDANCE,
            #[cfg(target_os = "macos")]
            DocumentError::Vision(_) => READER_GUIDANCE,
            DocumentError::InvalidDestination => {
                "Check the output folder and template for a file blocking a subfolder."
            }
            DocumentError::SelectPage => {
                "Select one page or choose PDF or TIFF for multiple pages."
            }
            DocumentError::InvalidPassword => {
                "Choose Protect PDF and enter a valid password twice."
            }
            DocumentError::DestinationChanged(_) | DocumentError::InspectDestination { .. } => {
                "Reopen Export to check the file again or choose Keep both."
            }
            DocumentError::Write(reason) if reason.kind() == std::io::ErrorKind::AlreadyExists => {
                "A file appeared at this path. Reopen Export and choose Keep both."
            }
            DocumentError::Write(_) | DocumentError::TemporaryFile(_) => {
                "Check available space and write access, or choose another folder."
            }
            DocumentError::Naming(_) => {
                "Check the naming model or use a filename template without recognized fields."
            }
            DocumentError::PdfSheetSize => "Choose a smaller paper size and retry the export.",
            _ => "",
        };
        status
    }
}

pub(super) fn describe_error(error: &dyn Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        message.push('\n');
        message.push_str(&error.to_string());
        source = error.source();
    }
    message
}
