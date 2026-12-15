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
    input_bytes: u64,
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
            input_bytes: 0,
            batch: ImportBatch::default(),
            page_number: 0,
            limit,
        }
    }

    pub(super) fn at_limit(&self) -> bool {
        self.limit
            .is_some_and(|pages| self.page_number >= pages as usize)
    }

    pub(super) fn receive(
        &mut self,
        bands: Vec<Result<Band, &'static str>>,
        paths: Vec<PathBuf>,
    ) -> Result<(), ScannerError> {
        if self.use_bands {
            for band in bands {
                let band = band.map_err(band_error)?;
                let total = self.input_bytes.saturating_add(band.bytes.len() as u64);
                self.preview.page_limits().check_input(total)?;
                let page = match &mut self.page {
                    Some(page) => page,
                    None => {
                        self.preview.check_raster(band.size, band.decoded_bytes())?;
                        self.page.insert(Raster::new(&band).map_err(band_error)?)
                    }
                };
                page.append(band).map_err(band_error)?;
                self.input_bytes = total;
                self.preview.update(|| Some(page.preview()));
                if page.complete()
                    && let Some(page) = self.page.take()
                {
                    self.input_bytes = 0;
                    self.page_number += 1;
                    let name = format!("Scan {:03}", self.page_number);
                    let image = page.into_image().map_err(band_error)?;
                    match Page::from_image(image, name.clone()) {
                        Ok(page) => self.preview.accept(&mut self.batch, page)?,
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
                let visit = crate::document::decode::visit(
                    &path,
                    |size| self.preview.check_size(size),
                    |page| {
                        self.preview
                            .update(|| Some((page.preview(), page.uncropped_dimensions())));
                        if let Err(error) = self.preview.accept(&mut self.batch, page) {
                            return std::ops::ControlFlow::Break(error);
                        }
                        self.page_number += 1;
                        std::ops::ControlFlow::Continue(())
                    },
                );
                match visit {
                    Ok(std::ops::ControlFlow::Break(error)) => return Err(error),
                    Ok(std::ops::ControlFlow::Continue(())) => {}
                    Err(ScannerError::Snapshot(error)) => {
                        self.page_number += 1;
                        self.batch.failures.push((path, error));
                    }
                    Err(error) => return Err(error),
                }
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
            } else if self.page_number == 0 {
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
