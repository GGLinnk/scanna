//! Local image files act as repeatable acquisition sources for saved scan workflows.

use super::{Acquisition, ScanPreview, ScanRequest, Scanner, ScannerError, Source};
use crate::{Page, ScanArea};
use std::{
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use url::Url;

pub(super) const PREFIX: &str = "file:";

impl Scanner {
    /// Returns whether this scanner reads a local image or multipage document.
    pub fn is_file(&self) -> bool {
        self.id.starts_with(PREFIX)
    }

    /// Creates a local image source without opening or reading the file.
    ///
    /// The scanner rereads the image for each capture and preserves all pages of a TIFF.
    ///
    /// # Errors
    ///
    /// The input must be an absolute local path with a file name.
    pub fn from_file(path: &Path) -> Result<Self, ScannerError> {
        let url = Url::from_file_path(path).map_err(|_| ScannerError::FileSource)?;
        if url.host().is_some() {
            return Err(ScannerError::FileSource);
        }
        let name = path.file_name().ok_or(ScannerError::FileSource)?;
        Ok(Self {
            id: url.to_string(),
            label: format!("File · {}", name.to_string_lossy()),
        })
    }

    /// Restores an encoded file source from its saved identifier.
    ///
    /// # Errors
    ///
    /// Rejects other URL schemes, credentials, remote paths and fragments.
    pub fn from_file_id(id: &str) -> Result<Self, ScannerError> {
        Self::from_file(&path(id)?)
    }
}

fn path(id: &str) -> Result<PathBuf, ScannerError> {
    let url = Url::parse(id).map_err(|_| ScannerError::FileSource)?;
    if url.scheme() != "file"
        || url.host().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(ScannerError::FileSource);
    }
    let path = url.to_file_path().map_err(|_| ScannerError::FileSource)?;
    if !path.is_absolute() || path.file_name().is_none() {
        return Err(ScannerError::FileSource);
    }
    Ok(path)
}

pub(super) fn sources(id: &str) -> Result<Vec<Source>, ScannerError> {
    if !path(id)?.is_file() {
        return Err(ScannerError::FileSource);
    }
    Ok(vec![Source {
        id: "file".into(),
        label: "All pages in file".into(),
        feeder: false,
        duplex: false,
        resolution: None,
        color: None,
        brightness: None,
        contrast: None,
    }])
}

pub(super) fn acquire(
    request: &ScanRequest,
    cancel: &AtomicBool,
    preview: &ScanPreview,
) -> Result<Acquisition, ScannerError> {
    request.verify_feed(false, false)?;
    if request.source_id != "file"
        || [
            request.resolution,
            request.color,
            request.brightness,
            request.contrast,
        ]
        .iter()
        .any(Option::is_some)
    {
        return Err(ScannerError::SourceMissing);
    }
    let mut result = Acquisition::default();
    if !cancel.load(Ordering::Relaxed) {
        let path = path(&request.scanner_id)?;
        let visit = crate::document::decode::visit(
            &path,
            |bytes| preview.check_decoded(bytes),
            |page| {
                if cancel.load(Ordering::Relaxed) {
                    return ControlFlow::Break(());
                }
                result.accept_local(crop(page, request.area), preview)?;
                if request.preview || cancel.load(Ordering::Relaxed) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        );
        match visit {
            Ok(_) => {}
            Err(ScannerError::Snapshot(error)) => result.batch.failures.push((path, error)),
            Err(error) => result.issue = Some(error),
        }
    }
    result.finish_local(cancel.load(Ordering::Relaxed), preview)
}

fn crop(page: Page, area: Option<ScanArea>) -> Result<Page, ScannerError> {
    let Some(area) = area else {
        return Ok(page);
    };
    let dpi = page.dpi().ok_or(ScannerError::Area)?;
    let [x, y, width, height] = area.pixels_within(page.dimensions(), dpi)?;
    let image = page.render()?.crop_imm(x, y, width, height);
    let mut cropped = Page::from_image(image, page.name().to_owned())?;
    cropped.set_dpi(Some(dpi));
    cropped.inherit_origin(&page);
    Ok(cropped)
}
