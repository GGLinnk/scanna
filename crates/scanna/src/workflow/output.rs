use crate::{DocumentError, ExportFormat, Page};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

const MAX_STEM_BYTES: usize = 180;

/// Automatic saves use a dedicated directory and never replace existing output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputPlan {
    /// Root directory for automatic output.
    pub directory: PathBuf,
    /// Filename stem with date, time, group, title, pages and counter substitutions.
    pub template: String,
    /// Save a completed acquisition or finished series without a dialog.
    pub automatic: bool,
}

impl Default for OutputPlan {
    fn default() -> Self {
        Self {
            directory: PathBuf::new(),
            template: "Scan {date} {counter}".into(),
            automatic: false,
        }
    }
}

impl OutputPlan {
    /// Rejects missing filenames and paths embedded in a filename template.
    pub fn valid(&self) -> bool {
        (!self.automatic || !self.directory.as_os_str().is_empty())
            && !self.template.trim().is_empty()
            && !self
                .template
                .contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
    }

    /// Resolves a portable filename stem, sanitizing text from the scanned page.
    pub fn stem(&self, pages: &[Page], title: &str, counter: usize) -> String {
        let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        let clock = format!("{:02}-{:02}-{:02}", now.hour(), now.minute(), now.second());
        let group = pages.first().and_then(Page::group).unwrap_or("Scanna");
        let digits = format!("{counter:04}");
        let value = self
            .template
            .replace("{date}", &now.date().to_string())
            .replace("{time}", &clock)
            .replace("{pages}", &pages.len().to_string())
            .replace("{counter}", &digits)
            .replace("{group}", group)
            .replace("{title}", title.lines().next().unwrap_or("Scanna"));
        let clipped = value.len() > MAX_STEM_BYTES;
        let clean: String = value[..value.floor_char_boundary(MAX_STEM_BYTES)]
            .chars()
            .map(|c| {
                if c.is_control() || "/\\:*?\"<>|".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let name = clean.trim_matches([' ', '.']);
        let name = if name.is_empty() { "Scanna" } else { name };
        // Truncation can hide a counter at the end of a long OCR title.
        if (clipped && self.template.contains("{counter}"))
            || (counter > 1 && !self.template.contains("{counter}"))
        {
            format!("{name} {digits}")
        } else {
            name.to_string()
        }
    }

    /// Writes each image separately or the complete document as one file.
    ///
    /// # Errors
    ///
    /// An invalid destination or a failed encoder stops the batch without replacing existing files.
    pub fn save(
        &self,
        pages: &[Page],
        format: ExportFormat,
        title: &str,
    ) -> Result<Vec<PathBuf>, DocumentError> {
        if pages.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        if !self.valid() || self.directory.as_os_str().is_empty() {
            return Err(DocumentError::InvalidDestination);
        }
        std::fs::create_dir_all(&self.directory).map_err(DocumentError::Write)?;
        let mut paths = Vec::new();
        let mut counter = 1usize;
        for chunk in pages.chunks(if format.is_multipage() {
            pages.len()
        } else {
            1
        }) {
            loop {
                let stem = self.stem(chunk, title, counter);
                let path = self
                    .directory
                    .join(format!("{stem}.{}", format.extension()));
                counter = counter
                    .checked_add(1)
                    .ok_or(DocumentError::InvalidDestination)?;
                if Path::try_exists(&path).map_err(DocumentError::Read)? {
                    continue;
                }
                match format.write_new(chunk, &path) {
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
}
