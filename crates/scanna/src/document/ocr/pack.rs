//! Install trusted local models without replacing the pair used by existing profiles.

use super::{LocalOcr, ModelPair, OcrProvider, Recognition};
use crate::document::DocumentError;
use rten::Model;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const ACTIVE: &str = "current.json";
const DIGEST_LENGTH: usize = 64;
const MODEL_BYTES: u64 = 64 * 1024 * 1024;
const RECORD_BYTES: u64 = 1024;

/// An installed detector and recognizer pinned by their SHA-256 digests.
///
/// A digest detects subsequent changes and cannot establish the publisher's identity.
/// Only install models you trust.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrPack {
    directory: PathBuf,
    detection: String,
    recognition: String,
}

impl OcrPack {
    /// Returns the model directory associated with a profile store.
    pub fn directory_for(config: &Path) -> PathBuf {
        let mut path = config.as_os_str().to_os_string();
        path.push(".ocr");
        PathBuf::from(path)
    }

    /// Copies two trusted ONNX files, verifies both copies and builds the engine.
    ///
    /// Each input must be a regular file of at most 64 MiB.
    /// The current selection changes only after both models pass validation.
    /// Older profiles retain their exact pair.
    ///
    /// # Errors
    ///
    /// Missing files, damaged copies, incompatible graphs and write errors stop installation.
    pub fn install(
        directory: &Path,
        detection: &Path,
        recognition: &Path,
    ) -> Result<Self, DocumentError> {
        fs::create_dir_all(directory).map_err(DocumentError::ModelStorage)?;
        let directory = directory
            .canonicalize()
            .map_err(DocumentError::ModelStorage)?;
        let (detection, detector) = stage_model(&directory, detection)?;
        let (recognition, recognizer) = stage_model(&directory, recognition)?;
        let pack = Self {
            directory,
            detection,
            recognition,
        };
        if !pack.valid() {
            return Err(DocumentError::InvalidPack);
        }
        LocalOcr::from_pair(
            ModelPair {
                paths: [detector.path().to_owned(), recognizer.path().to_owned()],
                hashes: Some(pack.digests().map(str::to_owned)),
            },
            None,
        )?;
        for (hash, file) in pack.digests().into_iter().zip([detector, recognizer]) {
            let path = pack.directory.join(format!("{hash}.onnx"));
            // Repair damaged copies while preserving the original profile digests.
            if !read_bounded(&path, MODEL_BYTES).is_ok_and(|bytes| digest(&bytes) == hash) {
                file.persist(&path)
                    .map_err(|error| DocumentError::ModelStorage(error.error))?;
            }
        }
        let pair = [&pack.detection, &pack.recognition];
        let bytes = serde_json::to_vec_pretty(&pair).map_err(|_| DocumentError::InvalidPack)?;
        stage(&pack.directory, &bytes)?
            .persist(pack.directory.join(ACTIVE))
            .map_err(|error| DocumentError::ModelStorage(error.error))?;
        Ok(pack)
    }

    /// Opens the currently installed pair and checks it against its installation record.
    ///
    /// # Errors
    ///
    /// An absent record, changed model or unsupported graph prevents use.
    pub fn open(directory: &Path) -> Result<Self, DocumentError> {
        let directory = directory
            .canonicalize()
            .map_err(DocumentError::ModelStorage)?;
        let bytes = read_bounded(&directory.join(ACTIVE), RECORD_BYTES)?;
        let [detection, recognition]: [String; 2] =
            serde_json::from_slice(&bytes).map_err(|_| DocumentError::InvalidPack)?;
        let pack = Self {
            directory,
            detection,
            recognition,
        };
        LocalOcr::from_pair(pack.pair()?, None)?;
        Ok(pack)
    }

    /// Selects this exact pair for capture, editing and export.
    pub fn settings(self) -> Recognition {
        Recognition {
            provider: OcrProvider::Pack,
            pack: Some(Box::new(self)),
            ..Recognition::default()
        }
    }

    /// Returns the SHA-256 digests in detector and recognizer order.
    pub fn digests(&self) -> [&str; 2] {
        [&self.detection, &self.recognition]
    }

    pub(super) fn valid(&self) -> bool {
        self.directory.is_absolute()
            && self.detection != self.recognition
            && self.digests().iter().all(|hash| {
                hash.len() == DIGEST_LENGTH && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
    }

    pub(super) fn pair(&self) -> Result<ModelPair, DocumentError> {
        if !self.valid() {
            return Err(DocumentError::InvalidPack);
        }
        Ok(ModelPair {
            paths: self
                .digests()
                .map(|hash| self.directory.join(format!("{hash}.onnx"))),
            hashes: Some(self.digests().map(str::to_owned)),
        })
    }
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn stage(directory: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, DocumentError> {
    let mut file =
        tempfile::NamedTempFile::new_in(directory).map_err(DocumentError::ModelStorage)?;
    file.write_all(bytes).map_err(DocumentError::ModelStorage)?;
    file.as_file()
        .sync_all()
        .map_err(DocumentError::ModelStorage)?;
    Ok(file)
}

fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, DocumentError> {
    let metadata = fs::metadata(path).map_err(DocumentError::ModelStorage)?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(DocumentError::InvalidPack);
    }
    let file = fs::File::open(path).map_err(DocumentError::ModelStorage)?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(DocumentError::ModelStorage)?;
    if bytes.len() as u64 > limit {
        return Err(DocumentError::InvalidPack);
    }
    Ok(bytes)
}

fn stage_model(
    directory: &Path,
    source: &Path,
) -> Result<(String, tempfile::NamedTempFile), DocumentError> {
    let bytes = read_bounded(source, MODEL_BYTES)?;
    Ok((digest(&bytes), stage(directory, &bytes)?))
}

pub(super) fn checked_model(path: &Path, hash: &str) -> Result<Model, DocumentError> {
    let bytes = read_bounded(path, MODEL_BYTES)?;
    if digest(&bytes) != hash {
        return Err(DocumentError::InvalidPack);
    }
    // Decode the exact bytes that passed validation, without reopening the file.
    Ok(Model::load(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_and_invalid_files_leave_no_retained_model() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("pack");
        let bad = temp.path().join("bad.onnx");
        let large = temp.path().join("large.onnx");
        fs::write(&bad, b"incompatible").unwrap();
        fs::File::create(&large)
            .unwrap()
            .set_len(MODEL_BYTES + 1)
            .unwrap();
        for path in [&large, &bad, &directory] {
            assert!(OcrPack::install(&directory, &bad, path).is_err());
            assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        }
    }
}
