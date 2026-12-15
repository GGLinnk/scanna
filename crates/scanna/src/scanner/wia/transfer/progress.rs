use crate::document::ImportBatch;
use std::path::PathBuf;

pub(super) struct Streams {
    folder: PathBuf,
    paths: Vec<PathBuf>,
    complete: usize,
    pub(super) decoded: Vec<ImportBatch>,
    pub(super) issue: Option<crate::ScannerError>,
    published: usize,
}

impl Streams {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            paths: Vec::new(),
            complete: 0,
            decoded: Vec::new(),
            issue: None,
            published: 0,
        }
    }

    pub(super) fn next_path(&self) -> PathBuf {
        self.folder
            .join(format!("Scan {:03}.bmp", self.paths.len() + 1))
    }

    pub(super) fn begin(&mut self, path: PathBuf) {
        self.paths.push(path);
    }

    pub(super) fn complete(&mut self) -> Option<PathBuf> {
        if self.complete == self.paths.len() {
            return None;
        }
        self.complete = self.paths.len();
        self.paths.last().cloned()
    }

    // A locked stream defers every later callback until Download releases the files.
    pub(super) fn next_face(&self) -> Option<usize> {
        (self.complete == self.decoded.len() + 1).then_some(self.published)
    }

    pub(super) fn published(&mut self, batch: ImportBatch, count: usize) {
        self.published += count;
        self.decoded.push(batch);
    }

    pub(super) fn paths(&self, success: bool) -> Vec<PathBuf> {
        let count = if success {
            self.paths.len()
        } else {
            self.complete
        };
        self.paths[..count].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_transfer_preserves_complete_pages_only() {
        let mut streams = Streams::new(PathBuf::from("spool"));
        let first = streams.next_path();
        streams.begin(first.clone());
        assert_eq!(streams.complete(), Some(first.clone()));
        let second = streams.next_path();
        streams.begin(second.clone());
        assert_eq!(streams.paths(false), vec![first.clone()]);
        assert_eq!(streams.paths(true), vec![first, second]);
    }
}
