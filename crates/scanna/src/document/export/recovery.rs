use super::{ExportFormat, ExportSettings};
use crate::{DocumentError, Page};
use std::path::{Path, PathBuf};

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
        let staged = self.stage(pages, destination, encoding, password)?;
        let saved = super::target::publish_numbered(staged, destination, numbers, |index| {
            format!(".recovered-{index}")
        })?;
        super::action::finish(encoding, saved)
    }
}
