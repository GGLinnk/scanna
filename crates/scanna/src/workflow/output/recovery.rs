//! Recover only finished views in the destination chosen for a failed scan.

use super::{BatchOptions, OutputPlan, ScanProfile, chunk_size, defaults};
use crate::{DocumentError, ExportFormat, ExportSettings, Page};
use std::path::{Path, PathBuf};

impl ScanProfile {
    /// Saves completed scans after the requested export fails.
    ///
    /// Pass the original output file to write numbered siblings such as `book.recovered-1.pdf`.
    /// Pass `None` to use numbered files in the profile's output folder with its page limit.
    /// A PDF stays an image-only PDF with the same password when provided.
    /// Other formats use a lossless PNG for each finished page.
    /// Recovery skips text recognition, custom names, groups, companions and post-save programs.
    ///
    /// # Errors
    ///
    /// Empty input, invalid protection, an inaccessible destination or a failed write stops recovery.
    /// Previously committed files remain intact.
    pub fn recover_after_failure(
        &self,
        pages: &[Page],
        file: Option<&Path>,
        password: Option<&str>,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        if pages.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        let format = match self.format {
            ExportFormat::Pdf | ExportFormat::SearchablePdf => ExportFormat::Pdf,
            _ if password.is_some() => return Err(DocumentError::UnprotectedCopies),
            _ => ExportFormat::Png,
        };
        if password.is_some_and(|p| !ExportFormat::valid_password(p)) {
            return Err(DocumentError::InvalidPassword);
        }
        let encoding = ExportSettings::default();
        if let Some(file) = file {
            let path = file.with_extension(format.extension());
            let mut numbers = 1..=usize::MAX;
            return Page::for_output(pages)
                .chunks(chunk_size(format, 0))
                .map(|part| format.write_next(part, &path, &encoding, password, &mut numbers))
                .collect();
        }
        self.recover_folder(pages, format, encoding, password)
    }

    pub(super) fn recover_folder(
        &self,
        pages: &[Page],
        format: ExportFormat,
        export: ExportSettings,
        password: Option<&str>,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        let recovery = Self {
            format,
            export,
            output: OutputPlan {
                directory: self.output.directory.clone(),
                template: defaults::RECOVERY_TEMPLATE.into(),
                ..OutputPlan::default()
            },
            batch: BatchOptions {
                max_pages: self.batch.max_pages,
                ..BatchOptions::default()
            },
            ..Self::default()
        };
        match password {
            Some(password) => recovery.save_batch_protected(pages, "", password),
            None => recovery.save_batch(pages, ""),
        }
    }
}
