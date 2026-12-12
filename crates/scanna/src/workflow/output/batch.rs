use crate::ExportFormat;
use serde::{Deserialize, Serialize};

/// Organization and extra formats for a folder export.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BatchOptions {
    /// Write one document per group, keeping page order inside each group.
    pub per_group: bool,
    /// Maximum pages per multipage file, or zero for no limit.
    pub max_pages: usize,
    /// Batches in an explicitly repeated feeder run, or zero to wait until canceled.
    pub feeder_limit: u32,
    /// Additional exports for the same selection, deduplicated by extension.
    pub copies: Vec<ExportFormat>,
    /// Optional numbered overview written after the documents in each group.
    pub contact_sheet: Option<crate::ContactSheet>,
}

impl BatchOptions {
    /// Returns whether the selected output rules require a folder destination.
    pub fn needs_folder(&self) -> bool {
        self.per_group
            || self.max_pages > 0
            || !self.copies.is_empty()
            || self.contact_sheet.is_some()
    }
}
