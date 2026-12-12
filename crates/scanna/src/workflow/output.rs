mod batch;
mod defaults;
mod naming;

pub use batch::BatchOptions;
#[cfg(windows)]
use defaults::REPARSE_POINT;

use super::ScanProfile;
use crate::ExportSettings;
use crate::{DocumentError, ExportFormat, Page};
use naming::Fields;
pub use naming::Suggestion;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// Automatic saves use a dedicated directory and never replace existing output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputPlan {
    /// Root directory for automatic output.
    pub directory: PathBuf,
    /// Relative naming template with optional subfolders and document fields.
    pub template: String,
    /// Save a completed acquisition or finished series without a dialog.
    pub automatic: bool,
}

fn chunk_size(format: ExportFormat, limit: usize) -> usize {
    match (format.is_multipage(), limit) {
        (false, _) => 1,
        (true, 0) => usize::MAX,
        (true, n) => n,
    }
}

fn now() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

impl OutputPlan {
    /// Checks the destination and rejects absolute paths, traversal and unknown fields.
    pub fn valid(&self) -> bool {
        (!self.automatic || !self.directory.as_os_str().is_empty()) && naming::valid(&self.template)
    }

    /// Checks that a folder export has both a root directory and a valid template.
    pub fn can_save(&self) -> bool {
        !self.directory.as_os_str().is_empty() && self.valid()
    }

    /// Whether this naming template needs information from the first page.
    pub fn uses_document_fields(&self) -> bool {
        naming::needs_text(&self.template)
    }

    /// Resolves the final filename stem without any parent directories.
    pub fn stem(&self, pages: &[Page], title: &str, counter: usize) -> String {
        let fields = Fields {
            group: pages.first().and_then(Page::group),
            page_count: pages.len(),
            suggestion: &Suggestion::from_text(title),
            now: now(),
            profile: "Default",
            scanner: "Scanna",
            first_page: 1,
        };
        fields.render(
            self.template.rsplit('/').next().unwrap_or_default(),
            counter,
            true,
        )
    }

    /// Writes each image separately or the complete document as one file.
    ///
    /// # Errors
    ///
    /// Invalid destinations and encoder failures stop the batch without replacing existing files.
    pub fn save(
        &self,
        pages: &[Page],
        format: ExportFormat,
        title: &str,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        let fields = Fields {
            group: pages.first().and_then(Page::group),
            page_count: pages.len(),
            suggestion: &Suggestion::from_text(title),
            now: now(),
            profile: "Default",
            scanner: "Scanna",
            first_page: 1,
        };
        self.write_parts(pages, fields, format, 0, &ExportSettings::default(), None)
    }

    fn write_parts(
        &self,
        pages: &[Page],
        fields: Fields<'_>,
        format: ExportFormat,
        limit: usize,
        encoding: &ExportSettings,
        password: Option<&str>,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        if pages.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        if !self.can_save() {
            return Err(DocumentError::InvalidDestination);
        }
        let count = chunk_size(format, limit);
        self.write_chunks(
            pages,
            &fields,
            count,
            format.extension(),
            |chunk, _, path| format.write_with(chunk, path, encoding, false, password),
        )
    }

    fn write_chunks(
        &self,
        pages: &[Page],
        fields: &Fields<'_>,
        count: usize,
        extension: &str,
        write: impl Fn(&[Page], usize, &Path) -> Result<(), DocumentError>,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        std::fs::create_dir_all(&self.directory).map_err(DocumentError::Write)?;
        let mut paths = Vec::new();
        let mut counter = 1usize;
        for (index, chunk) in pages.chunks(count).enumerate() {
            let part = Fields {
                group: chunk.first().and_then(Page::group),
                page_count: chunk.len(),
                first_page: index * count + 1,
                ..*fields
            };
            loop {
                let path = self.resolve(&part, counter, extension)?;
                counter = counter
                    .checked_add(1)
                    .ok_or(DocumentError::InvalidDestination)?;
                if Path::try_exists(&path).map_err(DocumentError::Read)? {
                    continue;
                }
                match write(chunk, part.first_page, &path) {
                    Err(DocumentError::Write(e))
                        if e.kind() == std::io::ErrorKind::AlreadyExists =>
                    {
                        continue;
                    }
                    Err(e) => return Err(e),
                    Ok(()) => {
                        paths.push(path);
                        break;
                    }
                }
            }
        }
        Ok(paths)
    }

    fn relative_path(
        &self,
        fields: &Fields<'_>,
        counter: usize,
        extension: &str,
    ) -> Result<PathBuf, DocumentError> {
        let mut path = PathBuf::new();
        let mut segments = self.template.split('/');
        let leaf = segments
            .next_back()
            .ok_or(DocumentError::InvalidDestination)?;
        for segment in segments {
            path.push(fields.render(segment, counter, false));
        }
        let name = fields.render(leaf, counter, true);
        path.push(format!("{name}.{extension}"));
        Ok(path)
    }

    fn resolve(
        &self,
        fields: &Fields<'_>,
        counter: usize,
        extension: &str,
    ) -> Result<PathBuf, DocumentError> {
        let relative = self.relative_path(fields, counter, extension)?;
        let mut path = self.directory.clone();
        let folders = relative.parent().ok_or(DocumentError::InvalidDestination)?;
        for segment in folders {
            path.push(segment);
            match std::fs::create_dir(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                    return Err(DocumentError::Write(e));
                }
                _ => {}
            }
            // Never route recognized text through an existing link to another directory.
            let metadata = std::fs::symlink_metadata(&path).map_err(DocumentError::Read)?;
            if !metadata.is_dir() || metadata.is_symlink() {
                return Err(DocumentError::InvalidDestination);
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & REPARSE_POINT != 0 {
                    return Err(DocumentError::InvalidDestination);
                }
            }
        }
        Ok(self.directory.join(relative))
    }
}

impl ScanProfile {
    fn scanner_name(&self) -> &str {
        self.request
            .as_ref()
            .map_or("Scanna", |r| r.scanner_id.as_str())
    }

    /// Previews the first relative output path before checking for existing files.
    ///
    /// The preview uses cached text and skips recognition, model requests and filesystem access.
    /// Empty input uses a one-page example.
    /// The final name may change after reading the page or advancing the counter.
    ///
    /// # Errors
    ///
    /// Invalid template fields and unsafe folder components prevent a preview.
    pub fn preview_path<'a>(
        &self,
        pages: impl IntoIterator<Item = &'a Page>,
        profile_name: &str,
    ) -> Result<PathBuf, DocumentError> {
        if !naming::valid(&self.output.template) {
            return Err(DocumentError::InvalidDestination);
        }
        let mut pages = pages.into_iter();
        let first = pages.next();
        let group = first.and_then(Page::group);
        let capacity = chunk_size(self.format, self.batch.max_pages);
        let extra = pages
            .filter(|page| !self.batch.per_group || page.group() == group)
            .take(capacity - 1)
            .count();
        let text = first
            .filter(|_| self.output.uses_document_fields())
            .and_then(|page| page.cached_text(&self.export.recognition))
            .map(|layer| layer.text())
            .unwrap_or_default();
        let fields = Fields {
            group,
            page_count: 1 + extra,
            suggestion: &Suggestion::from_text(&text),
            now: now(),
            profile: profile_name,
            scanner: self.scanner_name(),
            first_page: 1,
        };
        self.output
            .relative_path(&fields, 1, self.format.extension())
    }

    /// Exports a selection using the profile's group, naming and page limit settings.
    ///
    /// OCR runs on each group's first page only when the name uses recognized fields.
    /// A later failure leaves completed output files intact.
    ///
    /// # Errors
    ///
    /// Empty input, invalid destinations, recognition failures and encoder errors stop the job.
    pub fn save_batch(
        &self,
        pages: &[Page],
        profile_name: &str,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        self.save_parts(pages, profile_name, None)
    }

    /// Recovers a scan in page order when group names cannot be assigned.
    ///
    /// The primary format, password and page limit still apply.
    /// The numbered files stay directly in the output directory.
    /// Recovery skips the filing template, model, companion files and post-save program.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid destination, unsupported protection or failed export.
    /// Any previously saved files remain intact.
    pub fn recover_ungrouped(
        &self,
        pages: &[Page],
        password: Option<&str>,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        let recovery = Self {
            format: self.format,
            output: OutputPlan {
                directory: self.output.directory.clone(),
                template: defaults::RECOVERY_TEMPLATE.into(),
                ..OutputPlan::default()
            },
            batch: BatchOptions {
                max_pages: self.batch.max_pages,
                ..BatchOptions::default()
            },
            export: ExportSettings {
                after_save: None,
                ..self.export.clone()
            },
            ..Self::default()
        };
        match password {
            Some(password) => recovery.save_batch_protected(pages, "", password),
            None => recovery.save_batch(pages, ""),
        }
    }

    /// Checks whether every output in this batch can be password protected.
    pub fn can_protect_batch(&self) -> bool {
        matches!(self.format, ExportFormat::Pdf | ExportFormat::SearchablePdf)
            && self.batch.copies.is_empty()
            && self.batch.contact_sheet.is_none()
    }

    /// Writes each group and page range as a separately encrypted PDF.
    ///
    /// The password applies to this call only and is never part of a profile.
    /// Existing documents keep their names and contents.
    ///
    /// # Errors
    ///
    /// A non-PDF format, extra copies, a contact sheet or an invalid password stops the entire request before any file is created.
    /// A later failure leaves completed encrypted files intact.
    pub fn save_batch_protected(
        &self,
        pages: &[Page],
        profile_name: &str,
        password: &str,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        if !self.can_protect_batch() {
            return Err(DocumentError::UnprotectedCopies);
        }
        if !ExportFormat::valid_password(password) {
            return Err(DocumentError::InvalidPassword);
        }
        self.save_parts(pages, profile_name, Some(password))
    }

    fn save_parts(
        &self,
        pages: &[Page],
        profile_name: &str,
        password: Option<&str>,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        if pages.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        if !self.output.can_save() {
            return Err(DocumentError::InvalidDestination);
        }
        if self
            .batch
            .contact_sheet
            .is_some_and(|layout| !layout.valid())
        {
            return Err(DocumentError::ContactSheet);
        }
        let mut groups = Vec::<Vec<Page>>::new();
        let mut indexes = std::collections::HashMap::new();
        for page in pages {
            let key = if self.batch.per_group {
                page.group()
            } else {
                None
            };
            let index = *indexes.entry(key).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[index].push(page.clone());
        }
        let use_fields = self.output.uses_document_fields();
        let model = self.naming_model.as_ref().filter(|_| use_fields);
        let ocr = (use_fields && model.is_none_or(|m| m.input.uses_text()))
            .then(|| self.export.recognition.engine())
            .transpose()?;
        let mut formats = vec![self.format];
        for &format in &self.batch.copies {
            if !formats.iter().any(|f| f.extension() == format.extension()) {
                formats.push(format);
            }
        }
        let time = now();
        let mut paths = Vec::new();
        for group in groups {
            let text = match &ocr {
                Some(engine) => engine.read(&group[0])?.text(),
                None => String::new(),
            };
            let suggestion = if let Some(model) = model {
                let frame = model
                    .input
                    .uses_image()
                    .then(|| group[0].render())
                    .transpose()?;
                model.suggest(&text, frame.as_ref())?
            } else {
                Suggestion::from_text(&text)
            };
            let fields = Fields {
                group: group[0].group(),
                page_count: group.len(),
                suggestion: &suggestion,
                now: time,
                profile: profile_name,
                scanner: self.scanner_name(),
                first_page: 1,
            };
            for &format in &formats {
                paths.extend(self.output.write_parts(
                    &group,
                    fields,
                    format,
                    self.batch.max_pages,
                    &self.export,
                    password,
                )?);
            }
            if let Some(layout) = self.batch.contact_sheet {
                paths.extend(self.output.write_chunks(
                    &group,
                    &fields,
                    layout.capacity(),
                    "contact.png",
                    |chunk, first_page, path| {
                        let sheet = layout.render(chunk, first_page)?;
                        ExportFormat::Png.write_with(&[sheet], path, &self.export, false, None)
                    },
                )?);
            }
        }
        Ok(paths)
    }
}
