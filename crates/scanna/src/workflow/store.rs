use super::ScanProfile;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
};

/// Named profiles shared by native and command line clients.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileStore {
    /// Stable alphabetical ordering for selectors and scripts.
    pub profiles: BTreeMap<String, ScanProfile>,
    /// Preferred profile when reopening the application.
    pub active: Option<String>,
    /// Explicit AirScan endpoints saved by the user.
    pub network: Vec<String>,
}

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
    /// The profile values or active profile reference are invalid.
    #[error("Invalid scan profile or active profile name")]
    Invalid,
}

impl ProfileStore {
    /// Locates the operating system's per-user settings file without creating it.
    pub fn path() -> Result<PathBuf, ProfileError> {
        Ok(directories::ProjectDirs::from("io", "GGLinnk", "Scanna")
            .ok_or(ProfileError::Directory)?
            .config_dir()
            .join("profiles.json"))
    }

    fn validate(&self) -> Result<(), ProfileError> {
        if self
            .active
            .as_ref()
            .is_some_and(|name| !self.profiles.contains_key(name))
            || self
                .profiles
                .iter()
                .any(|(name, profile)| name.trim().is_empty() || !profile.valid())
        {
            return Err(ProfileError::Invalid);
        }
        Ok(())
    }

    /// Reads settings, accepting an absent file on the first launch.
    pub fn load(path: &Path) -> Result<Self, ProfileError> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let store: Self = serde_json::from_slice(&bytes)?;
        store.validate()?;
        Ok(store)
    }

    /// Writes a new settings file without replacing an existing configuration.
    ///
    /// # Errors
    ///
    /// Invalid profiles, a name collision or a storage failure leave existing data intact.
    pub fn create(&self, path: &Path) -> Result<(), ProfileError> {
        self.stage(path)?
            .persist_noclobber(path)
            .map_err(|error| error.error)?;
        Ok(())
    }

    /// Replaces the settings file only after validation and a complete write.
    pub fn save(&self, path: &Path) -> Result<(), ProfileError> {
        self.stage(path)?
            .persist(path)
            .map_err(|error| error.error)?;
        Ok(())
    }

    fn stage(&self, path: &Path) -> Result<tempfile::NamedTempFile, ProfileError> {
        self.validate()?;
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.flush()?;
        file.as_file().sync_all()?;
        Ok(file)
    }
}
