//! Reserve a new folder once and keep the order across flatbed transfers.

use crate::{DocumentError, ExportFormat};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const DIGITS: usize = 4;

#[derive(Default)]
pub(super) struct Sequence {
    folder: Option<PathBuf>,
    pages: usize,
}

pub(super) fn check_directory(path: &Path) -> Result<(), DocumentError> {
    let info = path
        .symlink_metadata()
        .map_err(|reason| DocumentError::InspectDestination {
            path: path.to_owned(),
            reason,
        })?;
    if info.is_dir() && !crate::filesystem::is_link(&info) {
        Ok(())
    } else {
        Err(DocumentError::InvalidDestination)
    }
}

impl Sequence {
    pub(super) fn reserve(
        &mut self,
        root: &Path,
        format: ExportFormat,
    ) -> Result<PathBuf, DocumentError> {
        if self.folder.is_none() {
            for number in 1..=usize::MAX {
                let folder = root.join(format!("Scan {number:0DIGITS$}"));
                match fs::create_dir(&folder) {
                    Ok(()) => {
                        self.folder = Some(folder);
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(DocumentError::Write(error)),
                }
            }
        }
        let folder = self
            .folder
            .as_ref()
            .ok_or(DocumentError::InvalidDestination)?;
        check_directory(folder)?;
        self.pages = self
            .pages
            .checked_add(1)
            .ok_or(DocumentError::InvalidDestination)?;
        Ok(folder.join(format!(
            "Page {:0DIGITS$}.{}",
            self.pages,
            format.extension()
        )))
    }
}
