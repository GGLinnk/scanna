//! Save processed page images independently of the final document.

mod sequence;
mod task;

use crate::{DocumentError, ExportFormat, Page, PageRotation, PageTurn, ScanPreview, ScanProfile};
use sequence::Sequence;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub use task::PageCopyTask;

/// One explicit request for unencrypted image copies during acquisition.
///
/// Reuse the same request for every transfer in a series. Clones share a
/// numbered subfolder. A new request reserves a different subfolder when
/// its first processed area is ready. This choice is never saved in a profile.
#[derive(Clone)]
pub struct PageCopies {
    directory: PathBuf,
    format: ExportFormat,
    sequence: Arc<Mutex<Sequence>>,
    rotation: PageRotation,
}

impl PageCopies {
    /// Single-image encoders offered for each completed area.
    pub const FORMATS: [ExportFormat; 7] = [
        ExportFormat::Png,
        ExportFormat::Tiff,
        ExportFormat::Jpeg,
        ExportFormat::WebP,
        ExportFormat::JpegXl,
        ExportFormat::Bmp,
        ExportFormat::Gif,
    ];

    /// Sets the parent directory and image format without touching the disk.
    ///
    /// # Errors
    ///
    /// Rejects an empty path and document or text formats.
    pub fn new(directory: &Path, format: ExportFormat) -> Result<Self, DocumentError> {
        if directory.as_os_str().is_empty() {
            return Err(DocumentError::InvalidDestination);
        }
        if !Self::FORMATS.contains(&format) {
            return Err(DocumentError::UnsupportedExtension);
        }
        Ok(Self {
            directory: directory.to_owned(),
            format,
            sequence: Arc::default(),
            rotation: PageRotation::Keep,
        })
    }

    /// Applies a manual turn to each copy after automatic orientation and cropping.
    #[must_use]
    pub fn with_turn(self, turn: Option<PageTurn>) -> Self {
        self.with_rotation(turn.map_or(PageRotation::Keep, PageRotation::Turn))
    }

    /// Chooses a relative turn or a physical orientation for each processed area.
    #[must_use]
    pub fn with_rotation(mut self, rotation: PageRotation) -> Self {
        self.rotation = rotation;
        self
    }

    /// Checks the parent directory without reserving any file names.
    ///
    /// # Errors
    ///
    /// Rejects missing directories, files and links.
    pub fn check_directory(&self) -> Result<(), DocumentError> {
        sequence::check_directory(&self.directory)
    }

    /// Adds a bounded image writer to the physical page notifications.
    ///
    /// Pass the returned preview to the acquisition and call
    /// [PageCopyTask::finish] after it stops, even after cancellation.
    /// The writer uses the profile's framing and cleanup, before any later
    /// edits or removal of blank backs from the completed duplex batch.
    /// It never runs a post-save command or records TIFF group names.
    ///
    /// # Errors
    ///
    /// Rejects invalid profiles and previews. Starting the worker can fail.
    pub fn attach(
        &self,
        profile: &ScanProfile,
        preview: ScanPreview,
    ) -> io::Result<(ScanPreview, PageCopyTask)> {
        if !profile.valid()
            || profile
                .request
                .as_ref()
                .is_none_or(|request| request.preview)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Choose a capture source for page copies",
            ));
        }
        PageCopyTask::start(self.clone(), profile.clone(), preview)
    }

    fn destination(&self) -> Result<PathBuf, DocumentError> {
        self.check_directory()?;
        self.sequence
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .reserve(&self.directory, self.format)
    }

    fn write(
        &self,
        mut page: Page,
        profile: &ScanProfile,
        path: &Path,
    ) -> Result<PathBuf, DocumentError> {
        self.rotation.apply(&mut page);
        page.include_group_in_tiff(false);
        let mut settings = profile.export.clone();
        settings.after_save = None;
        self.format.write_to(
            &[page],
            &crate::ExportTarget::keep_both(path),
            &settings,
            None,
        )
    }
}
