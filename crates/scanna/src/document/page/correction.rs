use crate::TextLayer;
use std::sync::Arc;

/// Retain the original upright boxes across repeated edits, including omitted lines.
#[derive(Clone)]
pub(super) struct Correction {
    pub original: Arc<TextLayer>,
    pub edited: Arc<TextLayer>,
}
