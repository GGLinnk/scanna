use super::ScannerError;
use serde::{Deserialize, Serialize};
use std::io;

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

    pub(super) fn issue(self) -> Option<ScannerError> {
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
