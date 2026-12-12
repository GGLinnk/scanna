mod error;

use super::ScanProfile;
pub use error::ProfileError;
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

impl ProfileStore {
    /// Locates the operating system's per-user settings file without creating it.
    ///
    /// # Errors
    ///
    /// The operating system must provide a user configuration directory.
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
    ///
    /// # Errors
    ///
    /// An unreadable file or invalid configuration prevents loading.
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
    ///
    /// # Errors
    ///
    /// An invalid profile, a missing active profile or a failed write leaves existing settings intact.
    pub fn save(&self, path: &Path) -> Result<(), ProfileError> {
        self.stage(path)?
            .persist(path)
            .map_err(|error| error.error)?;
        Ok(())
    }

    /// Checks the last loaded settings before publishing an edit.
    ///
    /// The comparison uses the decoded profiles, so reformatting the file is harmless.
    /// The check detects earlier edits but does not lock out concurrent writers during replacement.
    ///
    /// # Errors
    ///
    /// Returns [`ProfileError::Changed`] when the saved settings differ from `previous`.
    /// Loading, validation and storage failures also stop the update.
    pub fn save_if_unchanged(&self, path: &Path, previous: &Self) -> Result<(), ProfileError> {
        let staged = self.stage(path)?;
        if Self::load(path)? != *previous {
            return Err(ProfileError::Changed);
        }
        staged.persist(path).map_err(|error| error.error)?;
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
