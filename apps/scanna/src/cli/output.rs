//! Keep completed scans available when a file export fails.

use std::{io::ErrorKind, path::Path};

use anyhow::{Context, Result, bail};
use scanna::{DocumentError, ExportTarget, Page, ScanProfile};

use super::{Options, capture};

pub(super) fn preflight(path: &Path, exclusive: bool, keep_both: bool) -> Result<ExportTarget> {
    if exclusive {
        match path.symlink_metadata() {
            Ok(_) => bail!("Output already exists at {}", path.display()),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error).with_context(|| path.display().to_string()),
        }
        Ok(ExportTarget::new_file(path))
    } else if keep_both {
        Ok(ExportTarget::keep_both(path))
    } else {
        Ok(ExportTarget::review(path)?)
    }
}

impl Options {
    pub(super) fn prepare_output(&mut self) -> Result<()> {
        self.target = self
            .output
            .as_deref()
            .map(|path| preflight(path, self.no_clobber || self.print_preview, self.keep_both))
            .transpose()?;
        Ok(())
    }

    pub(super) fn check_scan_destination(&self, profile: &ScanProfile) -> Result<()> {
        if self.print_to.is_some() {
            return Ok(());
        }
        if let Some(file) = &self.output {
            let directory = file
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            if !directory.is_dir() {
                bail!(
                    "Choose an existing output directory before scanning: {}",
                    directory.display()
                );
            }
            if file.is_dir() {
                bail!("Choose a file as the scan destination: {}", file.display());
            }
        } else {
            // A new folder is allowed if the closest existing ancestor is a directory.
            for path in profile
                .output
                .directory
                .ancestors()
                .filter(|p| !p.as_os_str().is_empty())
            {
                match path.metadata() {
                    Ok(metadata) if metadata.is_dir() => break,
                    Ok(_) => bail!(
                        "A file blocks the scan output directory at {}",
                        path.display()
                    ),
                    Err(error)
                        if matches!(
                            error.kind(),
                            ErrorKind::NotFound | ErrorKind::NotADirectory
                        ) => {}
                    Err(error) => return Err(error).with_context(|| path.display().to_string()),
                }
            }
        }
        Ok(())
    }

    pub(super) fn save_files(
        &self,
        pages: &mut [Page],
        profile: &ScanProfile,
        password: Option<&str>,
        capture: Option<&capture::Completion>,
    ) -> Result<()> {
        let partial = matches!(
            capture,
            Some(capture::Completion::Stopped | capture::Completion::Failed(_))
        );
        if !self.groups.is_empty() {
            if self.groups.len() < pages.len() || (!partial && self.groups.len() != pages.len()) {
                // Imports can be read again. A scanner may already have fed the entire stack.
                if capture.is_some() {
                    let paths = if let Some(path) = &self.output {
                        let mut encoding = profile.export.clone();
                        encoding.after_save = None;
                        profile
                            .format
                            .write_recovered(pages, path, &encoding, password)
                            .map(|saved| vec![saved])
                    } else {
                        profile.recover_ungrouped(pages, password)
                    }
                    .context("Cannot match the group names or save the completed scans")?;
                    for path in paths {
                        super::diagnostic(format_args!(
                            "Recovered without groups at {}",
                            path.display()
                        ));
                    }
                }
                bail!("Supply one group name per output page");
            }
            for (page, name) in pages.iter_mut().zip(&self.groups) {
                page.set_group(name);
            }
        }
        if self.keep_tiff_groups {
            for page in pages.iter_mut() {
                page.include_group_in_tiff(true);
            }
        }
        if let Some(path) = &self.output {
            if partial {
                let saved = profile
                    .format
                    .write_recovered(pages, path, &profile.export, password)
                    .with_context(|| path.display().to_string())?;
                if saved != *path {
                    super::diagnostic(format_args!(
                        "Kept the original. Saved completed pages to {}",
                        saved.display()
                    ));
                }
            } else if self.print_preview {
                scanna::PrintPreview::all(pages)?
                    .write_pdf(path, password)
                    .with_context(|| path.display().to_string())?;
            } else {
                let target = self.target.as_ref().context("Missing file destination")?;
                let saved = profile
                    .format
                    .write_to(pages, target, &profile.export, password)
                    .with_context(|| path.display().to_string())?;
                if self.keep_both {
                    println!("{}", saved.display());
                }
            }
        } else {
            let name = self.profile.as_deref().unwrap_or("Default");
            let saved = profile.save_batch_report(pages, name, password).map_err(|failure| {
                for path in failure.committed.iter() {
                    // The original post-save error already names the final file.
                    if !matches!(&failure.reason, DocumentError::AfterSave { file, .. } if file == path) {
                        super::diagnostic(format_args!("Saved before failure at {}", path.display()));
                    }
                }
                if let Some(path) = failure.destination {
                    super::diagnostic(format_args!("Could not save {}", path.display()));
                }
                failure.reason
            })?;
            for path in saved {
                println!("{}", path.display());
            }
        }
        Ok(())
    }

    pub(super) fn recover_file_error(
        &self,
        error: anyhow::Error,
        pages: &[Page],
        profile: &ScanProfile,
        password: Option<&str>,
    ) -> anyhow::Error {
        let Some(reason) = error.downcast_ref::<DocumentError>() else {
            // A group count mismatch with successful recovery is reported separately.
            return error;
        };
        if matches!(reason, DocumentError::AfterSave { .. })
            && (self.output.is_some() || one_primary_file(profile, pages))
        {
            return error;
        }
        self.recover_scan(error, pages, profile, password)
    }

    pub(super) fn recover_scan(
        &self,
        error: anyhow::Error,
        pages: &[Page],
        profile: &ScanProfile,
        password: Option<&str>,
    ) -> anyhow::Error {
        match profile.recover_after_failure(pages, self.output.as_deref(), password) {
            Ok(paths) => {
                for path in paths {
                    super::diagnostic(format_args!("Recovered scan at {}", path.display()));
                }
                let count = pages.len();
                let noun = if count == 1 { "page" } else { "pages" };
                error.context(format!(
                    "Export failed. Recovered {count} completed {noun} without OCR"
                ))
            }
            Err(failure) => error.context(format!(
                "Export failed for {} completed pages. Recovery also failed: {failure:#}",
                pages.len()
            )),
        }
    }
}

fn one_primary_file(profile: &ScanProfile, pages: &[Page]) -> bool {
    if pages.len() <= 1 {
        return true;
    }
    profile.format.is_multipage()
        && (profile.batch.max_pages == 0 || pages.len() <= profile.batch.max_pages)
        && (!profile.batch.per_group || pages.windows(2).all(|p| p[0].group() == p[1].group()))
}
