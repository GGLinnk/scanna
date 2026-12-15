use std::{
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use super::{DocumentError, Page, decode};

/// Successfully decoded pages and individual input failures in source order.
#[derive(Default)]
pub struct ImportBatch {
    /// Successfully decoded pages in input order.
    pub pages: Vec<Page>,
    /// Source paths paired with their individual decoding failures.
    pub failures: Vec<(PathBuf, DocumentError)>,
}

impl ImportBatch {
    /// Visits the pages of one file in order as they become available.
    ///
    /// Return [`ControlFlow::Break`] to stop before decoding the next page.
    /// Reaching the end of the file returns [`ControlFlow::Continue`].
    ///
    /// # Errors
    ///
    /// Reading, decoding or storing a page can fail after earlier pages reached the visitor.
    /// Those pages remain usable.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use scanna::ImportBatch;
    /// use std::{ops::ControlFlow, path::Path};
    ///
    /// let first = ImportBatch::visit_path(Path::new("book.tiff"), ControlFlow::Break)?;
    /// let cover = first.break_value();
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn visit_path<B>(
        path: &Path,
        visit: impl FnMut(Page) -> ControlFlow<B>,
    ) -> Result<ControlFlow<B>, DocumentError> {
        decode::visit(path, |_| Ok(()), visit)
    }

    /// Visits every image in an encoded document, in directory order for a TIFF.
    ///
    /// The visitor takes ownership of each completed page.
    /// Return [ControlFlow::Break] to stop before decoding the next image.
    /// Use [Page::from_encoded] to read only the first image.
    ///
    /// # Errors
    ///
    /// A decoding or storage error stops the visit and leaves earlier pages usable.
    pub fn visit_encoded<B>(
        bytes: &[u8],
        name: &str,
        visit: impl FnMut(Page) -> ControlFlow<B>,
    ) -> Result<ControlFlow<B>, DocumentError> {
        decode::visit_encoded(bytes, name, |_| Ok(()), visit)
    }

    /// Keeps readable images in input order and reports failures individually.
    pub fn from_paths(paths: Vec<PathBuf>) -> Self {
        let mut batch = Self::default();
        for path in paths {
            if let Err(error) = Self::visit_path(&path, |page| {
                batch.pages.push(page);
                ControlFlow::<()>::Continue(())
            }) {
                batch.failures.push((path, error));
            }
        }
        batch
    }
}
