use crate::document::Recognition;
use std::path::PathBuf;

/// Persistent options for individual documents and folder exports.
///
/// The default preserves eligible original JPEGs and runs the bundled offline recognizer.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportSettings {
    /// Engine and optional system language for text, naming and orientation.
    pub recognition: Recognition,
    /// Recompress JPEG and PDF images at this quality, from 1 through 100.
    pub jpeg_quality: Option<u8>,
    /// Trusted program to run after committing a file.
    ///
    /// The program receives one absolute filename argument.
    /// Only enable this in profiles from a trusted source.
    pub after_save: Option<PathBuf>,
}

impl ExportSettings {
    /// Checks image quality, language and the optional program path without starting a process.
    pub fn valid(&self) -> bool {
        self.jpeg_quality
            .is_none_or(|value| (1..=100).contains(&value))
            && self.recognition.valid()
            && self
                .after_save
                .as_deref()
                .is_none_or(crate::document::program::valid)
    }
}
