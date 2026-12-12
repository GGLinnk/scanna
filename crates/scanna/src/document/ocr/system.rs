use crate::DocumentError;

/// Availability of the system text reader in the calling application.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SystemOcr {
    /// This platform has no integrated reader in Scanna.
    Unsupported,
    /// A native reader exists but this system version cannot list its languages.
    ManualLanguage,
    /// Windows requires a process with package identity.
    PackageRequired,
    /// The system reported the language tags it can use for recognition.
    Available {
        /// Supported tags in sorted order, empty when no languages are installed.
        languages: Vec<String>,
    },
}

impl SystemOcr {
    /// Queries local language support without reading a page or changing the system.
    ///
    /// Call from a worker thread to keep native language discovery off the UI thread.
    ///
    /// # Errors
    ///
    /// Returns the platform error when the system cannot enumerate its readers.
    pub fn discover() -> Result<Self, DocumentError> {
        #[cfg(any(windows, target_os = "macos"))]
        return super::native::languages();
        #[cfg(not(any(windows, target_os = "macos")))]
        Ok(Self::Unsupported)
    }

    #[cfg(any(windows, target_os = "macos", test))]
    pub(super) fn available(mut languages: Vec<String>) -> Self {
        languages.sort_by_key(|tag| tag.to_ascii_lowercase());
        languages.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
        Self::Available { languages }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_choices_are_sorted_without_duplicates_or_case_changes() {
        let catalog = SystemOcr::available(vec!["fr-FR".into(), "en-US".into(), "FR-fr".into()]);
        assert_eq!(
            catalog,
            SystemOcr::Available {
                languages: vec!["en-US".into(), "fr-FR".into()]
            }
        );
    }
}
