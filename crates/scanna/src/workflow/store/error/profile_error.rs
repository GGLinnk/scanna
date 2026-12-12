/// Profile errors keep invalid settings distinct from storage failures.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    /// The platform did not supply a configuration directory.
    #[error("No user configuration directory available")]
    Directory,
    /// Reading or replacing the settings file failed.
    #[error("Cannot access the profile file")]
    Io(#[from] std::io::Error),
    /// The profile file could not be decoded or encoded.
    #[error("Invalid profile data")]
    Json(#[from] serde_json::Error),
    /// A more recent version of the settings file was found.
    #[error("Profiles changed elsewhere. Reload the list before saving.")]
    Changed,
    /// The profile values or active profile reference are invalid.
    #[error("Invalid scan profile or active profile name")]
    Invalid,
}
