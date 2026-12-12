use crate::{DocumentError, ExportFormat, Page};
use std::path::PathBuf;

/// Keeps one image-only PDF for review when a scan cannot be printed.
///
/// The file contains each finished view once in the supplied order.
/// No print submission, text recognition or profile automation runs.
/// The caller receives a new path in the system temporary directory.
/// Move the file to permanent storage before the system removes temporary files.
///
/// # Errors
///
/// Empty input, storage and PDF encoding failures return a document error.
/// An incomplete recovery directory is removed on failure.
pub fn recover(pages: &[Page]) -> Result<PathBuf, DocumentError> {
    if pages.is_empty() {
        return Err(DocumentError::EmptyExport);
    }
    let mut builder = tempfile::Builder::new();
    builder.prefix("scanna-recovery-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let folder = builder.tempdir().map_err(DocumentError::TemporaryFile)?;
    let path = folder.path().join("Recovered.pdf");
    ExportFormat::Pdf.write_new(pages, &path)?;
    let _ = folder.keep();
    Ok(path)
}
