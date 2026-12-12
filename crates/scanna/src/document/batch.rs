use std::path::PathBuf;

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
    /// Keeps readable images in input order and reports failures individually.
    pub fn from_paths(paths: Vec<PathBuf>) -> Self {
        let mut batch = Self::default();
        for path in paths {
            if let Err(error) = decode::append(&path, &mut batch.pages) {
                batch.failures.push((path, error));
            }
        }
        batch
    }
}
