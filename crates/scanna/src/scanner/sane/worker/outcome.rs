use super::{ScannerError, packets};
use serde::{Deserialize, Serialize};
use std::{fs::File, io, path::Path};

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Outcome {
    Complete,
    FeederEmpty,
    SourceMissing,
    Area,
    PageLimit,
    Raster,
    Driver(i32),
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
            Self::Raster => ScannerError::Raster,
            Self::Driver(status) => ScannerError::Sane {
                action: "transfer the scan",
                status,
            },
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
