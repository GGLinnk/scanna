//! Commit one complete reply for the exact query before the driver unloads.

use super::{Maintenance, Query, Scanner, ScannerError, Source};
use crate::scanner::sane::{defaults, worker::packets};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Reply {
    Devices(Vec<Scanner>),
    Sources(Vec<Source>),
    Maintenance(Vec<Maintenance>),
}

#[derive(Debug, Serialize, Deserialize)]
enum Failure {
    Driver {
        action: String,
        status: i32,
    },
    SourceMissing,
    Library(String),
    Busy,
    #[cfg(windows)]
    SanePath,
    #[cfg(windows)]
    SaneDebug,
}

impl TryFrom<ScannerError> for Failure {
    type Error = ScannerError;

    fn try_from(error: ScannerError) -> Result<Self, ScannerError> {
        Ok(match error {
            ScannerError::Sane { action, status } => Self::Driver {
                action: action.to_owned(),
                status,
            },
            ScannerError::SourceMissing => Self::SourceMissing,
            ScannerError::SaneLibrary(error) => Self::Library(error.to_string()),
            ScannerError::Busy => Self::Busy,
            #[cfg(windows)]
            ScannerError::SanePath => Self::SanePath,
            #[cfg(windows)]
            ScannerError::SaneDebug => Self::SaneDebug,
            other => return Err(other),
        })
    }
}

impl Failure {
    fn error(self) -> ScannerError {
        match self {
            Self::Driver { action, status } => {
                let Some(action) = [
                    defaults::INITIALIZE,
                    defaults::DISCOVER,
                    defaults::OPEN,
                    defaults::READ_OPTION,
                    defaults::SET_OPTION,
                ]
                .into_iter()
                .find(|&known| known == action) else {
                    return ScannerError::Interrupted;
                };
                ScannerError::Sane { action, status }
            }
            Self::SourceMissing => ScannerError::SourceMissing,
            Self::Library(reason) => ScannerError::SaneWorkerLibrary(io::Error::other(reason)),
            Self::Busy => ScannerError::Busy,
            #[cfg(windows)]
            Self::SanePath => ScannerError::SanePath,
            #[cfg(windows)]
            Self::SaneDebug => ScannerError::SaneDebug,
        }
    }
}

impl Reply {
    pub(super) fn publish(
        path: &Path,
        query: &Query,
        result: Result<Self, ScannerError>,
    ) -> Result<(), ScannerError> {
        let answer = match result {
            Ok(reply) => Ok(reply),
            Err(error) => Err(Failure::try_from(error)?),
        };
        packets::publish(path, |writer| {
            serde_json::to_writer(writer, &(query, answer)).map_err(io::Error::other)
        })
        .map_err(ScannerError::Start)
    }

    pub(super) fn read(path: &Path, expected: &Query) -> Result<Self, ScannerError> {
        let file = File::open(path).map_err(|_| ScannerError::Interrupted)?;
        let (query, result): (Query, Result<Self, Failure>) =
            serde_json::from_reader(BufReader::new(file)).map_err(|_| ScannerError::Interrupted)?;
        if query != *expected {
            return Err(ScannerError::Interrupted);
        }
        let reply = result.map_err(Failure::error)?;
        match (&query, &reply) {
            (Query::Devices, Self::Devices(_))
            | (Query::Sources(_), Self::Sources(_))
            | (Query::Maintenance(_), Self::Maintenance(_)) => Ok(reply),
            _ => Err(ScannerError::Interrupted),
        }
    }
}
