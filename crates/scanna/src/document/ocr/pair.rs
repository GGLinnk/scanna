//! The installed digests travel with the paths so validation and parsing share the same bytes.

use super::pack::checked_model;
use crate::DocumentError;
use rten::Model;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelPair {
    pub paths: [PathBuf; 2],
    pub hashes: Option<[String; 2]>,
}

impl ModelPair {
    pub fn load(&self) -> Result<[Model; 2], DocumentError> {
        let [detector, recognizer] = &self.paths;
        Ok(match &self.hashes {
            Some([detection, recognition]) => [
                checked_model(detector, detection)?,
                checked_model(recognizer, recognition)?,
            ],
            None => [Model::load_file(detector)?, Model::load_file(recognizer)?],
        })
    }
}
