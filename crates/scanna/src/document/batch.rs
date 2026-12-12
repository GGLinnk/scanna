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
        decode::visit(path, visit)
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
