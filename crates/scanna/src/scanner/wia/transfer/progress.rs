use crate::document::ImportBatch;
use std::{collections::HashMap, path::PathBuf};

pub(super) struct Streams {
    folder: PathBuf,
    paths: Vec<PathBuf>,
    complete: usize,
    pub(super) decoded: HashMap<PathBuf, ImportBatch>,
}

impl Streams {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            paths: Vec::new(),
            complete: 0,
            decoded: HashMap::new(),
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
