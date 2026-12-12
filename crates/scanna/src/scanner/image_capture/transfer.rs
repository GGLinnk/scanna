use std::path::{Path, PathBuf};

use crate::{
    document::{ImportBatch, Page},
    scanner::{Acquisition, ScanPreview, ScannerError},
};

use super::raster::{Band, Raster};

pub(super) struct Transfer<'a> {
    pub(super) directory: &'a Path,
    pub(super) use_bands: bool,
    preview: ScanPreview,
    page: Option<Raster>,
    batch: ImportBatch,
    page_number: usize,
    limit: Option<u32>,
}

impl<'a> Transfer<'a> {
    pub(super) fn new(
        directory: &'a Path,
        preview: ScanPreview,
        use_bands: bool,
        limit: Option<u32>,
    ) -> Self {
        Self {
            directory,
            preview,
            use_bands,
            page: None,
            batch: ImportBatch::default(),
            page_number: 0,
            limit,
        }
    }

    pub(super) fn at_limit(&self) -> bool {
        let received = self.batch.pages.len() + self.batch.failures.len();
        self.limit.is_some_and(|pages| received >= pages as usize)
    }

    pub(super) fn receive(
        &mut self,
        bands: Vec<Result<Band, &'static str>>,
        paths: Vec<PathBuf>,
    ) -> Result<(), ScannerError> {
        if self.use_bands {
            for band in bands {
                let band = band.map_err(band_error)?;
                let page = match &mut self.page {
                    Some(page) => page,
                    None => self.page.insert(Raster::new(&band).map_err(band_error)?),
                };
                page.append(band).map_err(band_error)?;
                self.preview.update(|| Some(page.preview()));
                if page.complete()
                    && let Some(page) = self.page.take()
                {
                    self.page_number += 1;
                    let name = format!("Scan {:03}", self.page_number);
                    let image = page.into_image().map_err(band_error)?;
                    match Page::from_image(image, name.clone()) {
                        Ok(mut page) => {
                            self.preview.completed(self.page_number - 1, &mut page);
                            self.batch.pages.push(page);
                        }
                        Err(error) => self.batch.failures.push((PathBuf::from(name), error)),
                    }
                }
            }
        } else {
            for path in paths {
                let path = match path.canonicalize() {
                    Ok(file) if file.starts_with(self.directory) => file,
                    result => {
                        // A missing file still consumes a physical side in a duplex job.
                        let error = result
                            .err()
                            .unwrap_or_else(|| std::io::ErrorKind::PermissionDenied.into());
                        self.batch
                            .failures
                            .push((path, crate::DocumentError::Read(error)));
                        self.page_number += 1;
                        continue;
                    }
                };
                let mut scanned = ImportBatch::from_paths(vec![path]);
                if let Some(page) = scanned.pages.last() {
                    self.preview
                        .update(|| Some((page.preview(), page.uncropped_dimensions())));
                }
                for page in &mut scanned.pages {
                    self.preview.completed(self.page_number, page);
                    self.page_number += 1;
                }
                self.page_number += scanned.failures.len();
                self.batch.pages.append(&mut scanned.pages);
                self.batch.failures.append(&mut scanned.failures);
            }
        }
        Ok(())
    }

    pub(super) fn finish(self, issue: Option<ScannerError>, canceled: bool) -> Acquisition {
        let issue = issue.or_else(|| {
            if canceled || self.at_limit() {
                None
            } else if self.page.is_some() {
                Some(band_error(
                    "The scanner stopped before sending the whole page.",
                ))
            } else if self.batch.pages.is_empty() && self.batch.failures.is_empty() {
                Some(ScannerError::EmptyScan)
            } else {
                None
            }
        });
        Acquisition {
            batch: self.batch,
            issue,
            canceled,
        }
    }
}

fn band_error(reason: &'static str) -> ScannerError {
    ScannerError::ImageCapture {
        action: "read the scan bands",
        reason: reason.into(),
    }
}
