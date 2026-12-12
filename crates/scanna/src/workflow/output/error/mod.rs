use crate::DocumentError;
use std::path::PathBuf;

/// A stopped folder export and the files it committed before stopping.
#[derive(Debug, thiserror::Error)]
#[error("Folder export stopped before completion")]
pub struct BatchFailure {
    /// Final paths in write order, including a file whose post-save program failed.
    ///
    /// Existing files, rejected destinations and temporary files are excluded.
    /// A post-save program can move or delete a file after Scanna commits it.
    pub committed: std::sync::Arc<[PathBuf]>,
    /// Candidate file that could not be committed, when the name was known.
    ///
    /// The field is empty if the failure occurred before naming or after commit.
    pub destination: Option<PathBuf>,
    /// Original error from validation, recognition, encoding or the post-save action.
    #[source]
    pub reason: DocumentError,
}
