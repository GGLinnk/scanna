//! Bind the choice made before a scan to the pathname used for the final export.

mod revision;
use super::defaults::FIRST_COPY;
use crate::DocumentError;
use revision::Revision;
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

enum Publication {
    Create,
    Copy,
    Replace(Box<Revision>),
}

/// A single-file destination reviewed before acquisition or encoding.
///
/// Use [Self::review] before a long operation and pass the result to
/// [crate::ExportFormat::write_to]. The final check catches edits made while
/// the document was being prepared, including changes of equal length.
/// Serialize concurrent writers when the check and the final rename must
/// be indivisible. A review does not lock the file.
pub struct ExportTarget {
    path: PathBuf,
    publication: Publication,
}

impl ExportTarget {
    /// Requires an unused path at publication, without opening any existing file.
    pub fn new_file(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            publication: Publication::Create,
        }
    }

    /// Keeps the requested name if free, otherwise tries numbered siblings in order.
    ///
    /// For example, a second copy of `Book.pdf` becomes `Book (2).pdf`.
    /// This choice never authorizes replacement.
    pub fn keep_both(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            publication: Publication::Copy,
        }
    }

    /// Records the current contents and metadata of an existing destination.
    ///
    /// A missing file permits creation only. Reading an existing file uses
    /// bounded memory and should run outside the interface thread.
    ///
    /// # Errors
    ///
    /// Rejects unreadable files, links, special files and changes during review.
    pub fn review(path: &Path) -> Result<Self, DocumentError> {
        let Some(revision) = Revision::read(path)? else {
            return Ok(Self::new_file(path));
        };
        Ok(Self {
            path: path.to_owned(),
            publication: Publication::Replace(Box::new(revision)),
        })
    }

    /// Returns the requested path before any automatic numbering.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the size of the file approved for replacement, including an empty file.
    pub fn existing_bytes(&self) -> Option<u64> {
        match &self.publication {
            Publication::Replace(revision) => Some(revision.bytes),
            _ => None,
        }
    }

    pub(super) fn publish(&self, staged: NamedTempFile) -> Result<PathBuf, DocumentError> {
        match &self.publication {
            Publication::Create => {
                staged
                    .persist_noclobber(&self.path)
                    .map_err(|error| DocumentError::Write(error.error))?;
            }
            Publication::Replace(revision) => {
                revision.confirm(&self.path)?;
                #[cfg(unix)]
                revision
                    .preserve_mode(staged.as_file())
                    .map_err(DocumentError::Write)?;
                staged
                    .persist(&self.path)
                    .map_err(|error| DocumentError::Write(error.error))?;
            }
            Publication::Copy => {
                return publish_numbered(
                    staged,
                    &self.path,
                    &mut std::iter::once(0).chain(FIRST_COPY..=usize::MAX),
                    |index| format!(" ({index})"),
                );
            }
        }
        Ok(self.path.clone())
    }
}

pub(super) fn publish_numbered(
    mut staged: NamedTempFile,
    destination: &Path,
    numbers: &mut impl Iterator<Item = usize>,
    suffix: impl Fn(usize) -> String,
) -> Result<PathBuf, DocumentError> {
    let stem = destination
        .file_stem()
        .ok_or(DocumentError::InvalidDestination)?;
    let mut path = destination.to_owned();
    for index in numbers {
        if index != 0 {
            let mut name = stem.to_owned();
            name.push(suffix(index));
            if let Some(extension) = destination.extension() {
                name.push(".");
                name.push(extension);
            }
            path.set_file_name(name);
        }
        // A file can appear between inspection and publication. Reuse the
        // complete encoded document if a competing writer took this name.
        match path.symlink_metadata() {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                match staged.persist_noclobber(&path) {
                    Ok(_) => return Ok(path),
                    Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                        staged = error.file;
                    }
                    Err(error) => return Err(DocumentError::Write(error.error)),
                }
            }
            Err(reason) => return Err(DocumentError::InspectDestination { path, reason }),
        }
    }
    Err(DocumentError::InvalidDestination)
}
