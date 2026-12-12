use crate::document::Recognition;
use std::path::PathBuf;

/// Persistent options for individual documents and folder exports.
///
/// Automatic PDF output keeps eligible JPEGs and compresses rendered grayscale and 16-bit pages losslessly.
/// The bundled recognizer runs offline.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportSettings {
    /// Engine and optional system language for text, naming and orientation.
    pub recognition: Recognition,
    /// Force lossy 8-bit JPEG compression for JPEG exports and every PDF page, from 1 through 100.
    ///
    /// Leave this unset for automatic compression.
    pub jpeg_quality: Option<u8>,
    /// Trusted program to run after committing a file.
    ///
    /// The program receives one absolute filename argument.
    /// Only enable this in profiles from a trusted source.
    pub after_save: Option<PathBuf>,
}

impl ExportSettings {
    /// Initial quality for JPEG encoding when the caller provides no numeric override.
    pub const DEFAULT_JPEG_QUALITY: u8 = super::defaults::JPEG_QUALITY;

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
