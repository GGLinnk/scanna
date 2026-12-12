use super::{ExportFormat, ExportSettings};
use crate::{DocumentError, Page};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

impl ExportFormat {
    /// Saves completed pages without replacing a previous document or recovery copy.
    ///
    /// An available destination keeps its name.
    /// A collision on `book.pdf` selects `book.recovered-1.pdf`, then the next free number.
    /// Returns the published path and keeps the requested encoder and password.
    ///
    /// # Errors
    ///
    /// Returns an error when the path is invalid or the recovered document cannot be saved.
    pub fn write_recovered(
        self,
        pages: &[Page],
        destination: &Path,
        encoding: &ExportSettings,
        password: Option<&str>,
    ) -> Result<PathBuf, DocumentError> {
        self.write_next(
            pages,
            destination,
            encoding,
            password,
            &mut (0..=usize::MAX),
        )
    }

    pub(crate) fn write_next(
        self,
        pages: &[Page],
        destination: &Path,
        encoding: &ExportSettings,
        password: Option<&str>,
        numbers: &mut impl Iterator<Item = usize>,
    ) -> Result<PathBuf, DocumentError> {
        let stem = destination
            .file_stem()
            .ok_or(DocumentError::InvalidDestination)?;
        let mut path = destination.to_owned();
        for index in numbers {
            if index != 0 {
                let mut name = stem.to_owned();
                name.push(format!(".recovered-{index}"));
                if let Some(extension) = destination.extension() {
                    name.push(".");
                    name.push(extension);
                }
                path.set_file_name(name);
            }
            // Avoid re-encoding a long document for every existing sibling.
            match path.symlink_metadata() {
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    match self.write_with(pages, &path, encoding, false, password) {
                        Ok(()) => return Ok(path),
                        Err(DocumentError::Write(error))
                            if error.kind() == ErrorKind::AlreadyExists => {}
                        Err(error) => return Err(error),
                    }
                }
                Err(error) => return Err(DocumentError::Read(error)),
            }
        }
        Err(DocumentError::InvalidDestination)
    }
}
