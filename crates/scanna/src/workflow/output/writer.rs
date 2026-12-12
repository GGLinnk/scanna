//! Record finalized files across all formats, page ranges and groups of one export.

use super::{BatchFailure, OutputPlan, chunk_size, naming::Fields};
use crate::{DocumentError, ExportFormat, ExportSettings, Page};
use std::path::{Path, PathBuf};

pub(super) struct BatchWriter<'a> {
    plan: &'a OutputPlan,
    committed: Vec<PathBuf>,
    destination: Option<PathBuf>,
}

impl<'a> BatchWriter<'a> {
    pub(super) fn record(
        plan: &'a OutputPlan,
        save: impl FnOnce(&mut Self) -> Result<(), DocumentError>,
    ) -> Result<Vec<PathBuf>, BatchFailure> {
        let mut writer = Self {
            plan,
            committed: Vec::new(),
            destination: None,
        };
        match save(&mut writer) {
            Ok(()) => Ok(writer.committed),
            Err(reason) => Err(BatchFailure {
                reason,
                committed: writer.committed.into(),
                destination: writer.destination,
            }),
        }
    }

    pub(super) fn write_parts(
        &mut self,
        pages: &[Page],
        fields: Fields<'_>,
        format: ExportFormat,
        limit: usize,
        encoding: &ExportSettings,
        password: Option<&str>,
    ) -> Result<(), DocumentError> {
        if pages.is_empty() {
            return Err(DocumentError::EmptyExport);
        }
        if !self.plan.can_save() {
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

    pub(super) fn write_chunks(
        &mut self,
        pages: &[Page],
        fields: &Fields<'_>,
        count: usize,
        extension: &str,
        write: impl Fn(&[Page], usize, &Path) -> Result<(), DocumentError>,
    ) -> Result<(), DocumentError> {
        std::fs::create_dir_all(&self.plan.directory).map_err(DocumentError::Write)?;
        let mut counter = 1usize;
        for (index, chunk) in pages.chunks(count).enumerate() {
            let part = Fields {
                group: chunk.first().and_then(Page::group),
                page_count: chunk.len(),
                first_page: index * count + 1,
                ..*fields
            };
            loop {
                let relative = self.plan.relative_path(&part, counter, extension)?;
                counter = counter
                    .checked_add(1)
                    .ok_or(DocumentError::InvalidDestination)?;
                let path = self.plan.directory.join(&relative);
                let result = self.plan.create_folders(&relative).and_then(|()| {
                    if path.try_exists().map_err(DocumentError::Read)? {
                        return Ok(false);
                    }
                    match write(chunk, part.first_page, &path) {
                        Err(DocumentError::Write(error))
                            if error.kind() == std::io::ErrorKind::AlreadyExists =>
                        {
                            Ok(false)
                        }
                        result => result.map(|()| true),
                    }
                });
                match result {
                    Ok(false) => continue,
                    Ok(true) => {
                        self.committed.push(path);
                        break;
                    }
                    Err(error) => {
                        if matches!(error, DocumentError::AfterSave { .. }) {
                            self.committed.push(path);
                        } else {
                            self.destination = Some(path);
                        }
                        return Err(error);
                    }
                }
            }
        }
        Ok(())
    }
}
