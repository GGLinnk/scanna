//! Keep a copy of the last file report separate from transient edit messages.

use super::{super::Workspace, Status};
use scanna::{BatchFailure, DocumentError};
use std::path::PathBuf;

impl Status {
    pub(in crate::desktop) fn has_report(&self) -> bool {
        !self.details.is_empty() || !self.files.is_empty()
    }

    pub(in crate::desktop::workspace) fn saved(paths: Vec<PathBuf>) -> Self {
        let text = match paths.as_slice() {
            [path] => format!("Saved {}", path.display()),
            _ => format!("Saved {}.", Self::quantity(paths.len(), "file")),
        };
        Self {
            files: paths.into(),
            ..Self::success(text)
        }
    }

    pub(in crate::desktop::workspace) fn batch_failure(failure: BatchFailure, open: usize) -> Self {
        let BatchFailure {
            reason,
            committed,
            destination,
        } = failure;
        let summary = if committed.is_empty() {
            "Batch export failed.".to_owned()
        } else {
            let count = Self::quantity(committed.len(), "file");
            if matches!(reason, DocumentError::AfterSave { .. }) {
                format!("Saved {count}. The post-save program failed and the batch stopped.")
            } else {
                format!("Batch stopped after saving {count}.")
            }
        };
        Self {
            files: committed,
            destination,
            ..Self::export_failure(&summary, &reason, open)
        }
    }
}

impl Workspace {
    pub(in crate::desktop::workspace) fn record_export(&mut self, status: Status) {
        if !status.files.is_empty() {
            self.last_export = Some(status.clone());
        }
        self.status = status;
    }
}
