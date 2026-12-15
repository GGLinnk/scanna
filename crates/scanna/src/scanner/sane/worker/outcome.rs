use super::{SanePageLimit, ScannerError, packets};
use serde::{Deserialize, Serialize};
use std::{fs::File, io, path::Path};

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Outcome {
    Complete,
    FeederEmpty,
    SourceMissing,
    Area,
    PageLimit,
    PageSize(SanePageLimit),
    ScanLimit(crate::ScanLimitExceeded),
    ImageLimit(crate::PageLimitExceeded),
    Raster,
    Driver(i32),
    OperatingSystem(i32),
    Failed(String),
}

impl Outcome {
    pub(super) fn from_transfer(result: Result<Option<ScannerError>, ScannerError>) -> Self {
        match result {
            Ok(None) => Self::Complete,
            Ok(Some(error)) | Err(error) => match error {
                ScannerError::FeederEmpty => Self::FeederEmpty,
                ScannerError::SourceMissing => Self::SourceMissing,
                ScannerError::PageLimit => Self::PageLimit,
                ScannerError::Area => Self::Area,
                ScannerError::Raster => Self::Raster,
                ScannerError::Sane { status, .. } => Self::Driver(status),
                ref reason @ ScannerError::Start(ref source) => {
                    if let Some(limit) = reason.scan_limit() {
                        Self::ScanLimit(limit)
                    } else if let Some(limit) = reason.page_size_limit() {
                        Self::ImageLimit(limit)
                    } else if let Some(limit) = reason.sane_page_limit() {
                        Self::PageSize(limit)
                    } else if let Some(code) = source.raw_os_error() {
                        Self::OperatingSystem(code)
                    } else {
                        Self::Failed(source.to_string())
                    }
                }
                reason => Self::Failed(reason.to_string()),
            },
        }
    }

    pub(super) fn publish(self, path: &Path, pages: usize) -> Result<(), ScannerError> {
        packets::publish(path, |writer| {
            serde_json::to_writer(writer, &(pages, self)).map_err(io::Error::other)
        })
        .map_err(ScannerError::Start)
    }

    pub(super) fn read(path: &Path, received: usize) -> Result<Option<ScannerError>, ScannerError> {
        let file = File::open(path).map_err(|_| ScannerError::Interrupted)?;
        let (pages, outcome): (usize, Self) =
            serde_json::from_reader(file).map_err(|_| ScannerError::Interrupted)?;
        if pages != received {
            return Err(ScannerError::Interrupted);
        }
        Ok(outcome.issue())
    }

    fn issue(self) -> Option<ScannerError> {
        Some(match self {
            Self::Complete => return None,
            Self::FeederEmpty => ScannerError::FeederEmpty,
            Self::SourceMissing => ScannerError::SourceMissing,
            Self::Area => ScannerError::Area,
            Self::PageLimit => ScannerError::PageLimit,
            Self::PageSize(limit) => limit.exceeded(),
            Self::ScanLimit(limit) => limit.into(),
            Self::ImageLimit(limit) => limit.into(),
            Self::Raster => ScannerError::Raster,
            Self::Driver(status) => ScannerError::Sane {
                action: "transfer the scan",
                status,
            },
            Self::OperatingSystem(code) => ScannerError::Start(io::Error::from_raw_os_error(code)),
            Self::Failed(reason) => ScannerError::Start(io::Error::other(reason)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_matching_report_can_confirm_the_transfer() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("report");
        assert!(Outcome::read(&path, 0).is_err());
        Outcome::Complete.publish(&path, 2).unwrap();
        assert!(matches!(Outcome::read(&path, 2), Ok(None)));
        assert!(matches!(
            Outcome::read(&path, 1),
            Err(ScannerError::Interrupted)
        ));
        assert!(Outcome::read(&path, 3).is_err());
        std::fs::write(&path, b"[2,").unwrap();
        assert!(Outcome::read(&path, 2).is_err());
    }

    #[test]
    fn a_page_size_failure_retains_the_original_limit_and_completed_count() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("report");
        let limit = SanePageLimit {
            mebibytes: 13.try_into().unwrap(),
        };
        Outcome::from_transfer(Ok(Some(limit.exceeded())))
            .publish(&path, 1)
            .unwrap();
        assert!(matches!(
            Outcome::read(&path, 0),
            Err(ScannerError::Interrupted)
        ));
        let failure = Outcome::read(&path, 1).unwrap().unwrap();
        assert_eq!(failure.sane_page_limit(), Some(limit));
        assert_eq!(ScannerError::PageLimit.sane_page_limit(), None);
        assert_eq!(ScannerError::DriverIdle.sane_page_limit(), None);
        assert_eq!(ScannerError::Raster.sane_page_limit(), None);
    }

    #[test]
    fn both_acquisition_limits_survive_the_worker_report() {
        use crate::ScanLimitExceeded;
        let ceiling = 7.try_into().unwrap();
        for rejected in [
            ScanLimitExceeded::Sides(ceiling),
            ScanLimitExceeded::Decoded(ceiling),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("report");
            Outcome::from_transfer(Ok(Some(rejected.into())))
                .publish(&path, 3)
                .unwrap();
            assert!(Outcome::read(&path, 2).is_err());
            let issue = Outcome::read(&path, 3).unwrap().unwrap();
            assert_eq!(issue.scan_limit(), Some(rejected));
            assert_eq!(issue.sane_page_limit(), None);
        }
    }

    #[test]
    fn page_limits_survive_the_worker_report_separately_from_sane_and_scan_limits() {
        use crate::{PageLimitExceeded, PageLimits};
        let limits = PageLimits::DEFAULT;
        for failure in [
            PageLimitExceeded::Input(limits.bytes),
            PageLimitExceeded::Pixels(limits.pixels),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let report = directory.path().join("report");
            Outcome::from_transfer(Ok(Some(failure.into())))
                .publish(&report, 1)
                .unwrap();
            let issue = Outcome::read(&report, 1).unwrap().unwrap();
            assert_eq!(issue.page_size_limit(), Some(failure));
            assert_eq!(issue.sane_page_limit(), None);
            assert_eq!(issue.scan_limit(), None);
        }
    }

    #[test]
    fn a_worker_io_error_preserves_the_system_code_or_the_original_detail() {
        let directory = tempfile::tempdir().unwrap();
        let missing = File::open(directory.path().join("absent")).unwrap_err();
        assert!(missing.raw_os_error().is_some());
        for source in [missing, io::Error::other("Cannot encode the side")] {
            let expected = (source.raw_os_error(), source.to_string());
            let transfer = Ok(Some(ScannerError::Start(source)));
            let result = Outcome::from_transfer(transfer).issue();
            let Some(ScannerError::Start(reported)) = result else {
                panic!("Missing worker error");
            };
            assert_eq!((reported.raw_os_error(), reported.to_string()), expected);
        }
    }

    #[test]
    fn a_closed_device_can_still_report_a_transfer_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("report");
        Outcome::FeederEmpty.publish(&path, 0).unwrap();
        assert!(matches!(
            Outcome::read(&path, 0),
            Ok(Some(ScannerError::FeederEmpty))
        ));
    }
}
