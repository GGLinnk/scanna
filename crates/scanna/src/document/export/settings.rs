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
    /// Set JPEG XL quality independently of JPEG and PDF.
    ///
    /// An unset value or 100 preserves every integer sample.
    /// Levels 1 through 99 compress color or grayscale with loss and preserve alpha.
    pub jpeg_xl_quality: Option<u8>,
    /// Trusted program to run after committing a file.
    ///
    /// The program receives one absolute filename argument.
    /// Only enable this in profiles from a trusted source.
    pub after_save: Option<PathBuf>,
}

impl ExportSettings {
    /// Initial quality for JPEG encoding when the caller provides no numeric override.
    pub const DEFAULT_JPEG_QUALITY: u8 = super::defaults::JPEG_QUALITY;

    /// Highest JPEG XL quality, equivalent to leaving the setting unset.
    pub const LOSSLESS_JPEG_XL_QUALITY: u8 = 100;

    /// Accepted quality levels for JPEG, PDF and JPEG XL.
    pub const QUALITY_RANGE: std::ops::RangeInclusive<u8> = 1..=Self::LOSSLESS_JPEG_XL_QUALITY;

    /// Checks image quality, language and the optional program path without starting a process.
    pub fn valid(&self) -> bool {
        [self.jpeg_quality, self.jpeg_xl_quality]
            .into_iter()
            .flatten()
            .all(|level| Self::QUALITY_RANGE.contains(&level))
            && self.recognition.valid()
            && self
                .after_save
                .as_deref()
                .is_none_or(crate::document::program::valid)
    }
}
