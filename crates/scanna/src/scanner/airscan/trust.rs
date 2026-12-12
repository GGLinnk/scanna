//! Private certificate authorities scoped to an exact HTTPS origin.

use super::{
    NetworkError,
    defaults::{MAX_ORIGINS, MAX_TRUST_BYTES},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::RwLock,
};
use ureq::tls::Certificate;
use url::{Origin, Url};

static ACTIVE: RwLock<Option<Authorities>> = RwLock::new(None);

struct Authorities {
    path: PathBuf,
    roots: HashMap<Origin, Certificate<'static>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Authority {
    origin: String,
    certificate: String,
    sha256: String,
}

impl crate::Scanner {
    /// Loads a private HTTPS authority list for subsequent AirScan connections in this process.
    ///
    /// Each origin specifies one PEM root and its SHA-256 digest.
    /// The new selection takes effect only after every entry passes the file and digest checks.
    /// Existing scan jobs keep their original connection settings.
    ///
    /// # Errors
    ///
    /// Use an absolute local JSON path with unique origins and matching companion files.
    pub fn set_airscan_trust(path: &Path) -> Result<(), NetworkError> {
        let selection = load(path)?;
        *ACTIVE.write().unwrap_or_else(|e| e.into_inner()) = Some(selection);
        Ok(())
    }

    /// Returns the path of the active authority list for this process.
    pub fn airscan_trust() -> Option<PathBuf> {
        ACTIVE
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|list| list.path.clone())
    }

    /// Restores the standard HTTPS roots for all subsequent connections.
    pub fn clear_airscan_trust() {
        *ACTIVE.write().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub(super) fn authority(base: &str) -> Result<Option<Certificate<'static>>, NetworkError> {
    let endpoint = Url::parse(base)?;
    let selection = ACTIVE.read().unwrap_or_else(|e| e.into_inner());
    Ok(selection
        .as_ref()
        .and_then(|list| list.roots.get(&endpoint.origin()).cloned()))
}

fn bounded(path: &Path) -> Result<Vec<u8>, NetworkError> {
    if !path.is_file() {
        return Err(NetworkError::Trust);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_TRUST_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| NetworkError::Trust)?;
    if bytes.len() as u64 > MAX_TRUST_BYTES {
        return Err(NetworkError::Trust);
    }
    Ok(bytes)
}

fn load(path: &Path) -> Result<Authorities, NetworkError> {
    if !path.is_absolute() {
        return Err(NetworkError::Trust);
    }
    let entries: Vec<Authority> =
        serde_json::from_slice(&bounded(path)?).map_err(|_| NetworkError::Trust)?;
    if entries.is_empty() || entries.len() > MAX_ORIGINS {
        return Err(NetworkError::Trust);
    }
    let mut roots = HashMap::new();
    for entry in entries {
        let origin = Url::parse(&entry.origin).map_err(|_| NetworkError::Trust)?;
        if origin.scheme() != "https"
            || !origin.has_host()
            || origin.path() != "/"
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.query().is_some()
            || origin.fragment().is_some()
        {
            return Err(NetworkError::Trust);
        }

        let name = &entry.certificate;
        if roots.contains_key(&origin.origin())
            || !name.ends_with(".pem")
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err(NetworkError::Trust);
        }
        let bytes = bounded(&path.with_file_name(name))?;
        let root = Certificate::from_pem(&bytes).map_err(|_| NetworkError::Trust)?;
        let hash = entry.sha256.replace(':', "");
        if !hash.eq_ignore_ascii_case(&hex::encode(Sha256::digest(root.der()))) {
            return Err(NetworkError::Fingerprint);
        }
        roots.insert(origin.origin(), root);
    }
    Ok(Authorities {
        path: path.to_owned(),
        roots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn private_roots_require_the_exact_origin_and_verified_der() {
        let directory = tempfile::tempdir().unwrap();
        let config = directory.path().join("trust.json");
        // Test the selection and fingerprint only. Rustls validates real X.509 data at connection time.
        fs::write(
            directory.path().join("device.pem"),
            "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n",
        )
        .unwrap();
        let mut entry = serde_json::json!({
            "origin":"https://SCANNER.local:443", "certificate":"device.pem",
            "sha256":hex::encode_upper(Sha256::digest([1, 2, 3]))
        });
        let save = |value: serde_json::Value| fs::write(&config, value.to_string()).unwrap();
        save(serde_json::json!([entry]));
        crate::Scanner::set_airscan_trust(&config).unwrap();
        let base = "https://scanner.local/eSCL";
        assert_eq!(authority(base).unwrap().unwrap().der(), [1, 2, 3]);
        assert!(
            authority("https://scanner.local:8443/eSCL")
                .unwrap()
                .is_none()
        );
        assert!(authority("https://second.local/eSCL").unwrap().is_none());
        assert!(authority("http://scanner.local/eSCL").unwrap().is_none());
        save(serde_json::json!([entry, entry]));
        assert!(matches!(
            crate::Scanner::set_airscan_trust(&config),
            Err(NetworkError::Trust)
        ));
        entry["sha256"] = serde_json::json!("00".repeat(32));
        save(serde_json::json!([entry]));
        assert!(matches!(
            crate::Scanner::set_airscan_trust(&config),
            Err(NetworkError::Fingerprint)
        ));
        assert_eq!(authority(base).unwrap().unwrap().der(), [1, 2, 3]);
        crate::Scanner::clear_airscan_trust();
        assert!(authority(base).unwrap().is_none());
        assert!(crate::Scanner::airscan_trust().is_none());
        for name in ["../device.pem", "dir/device.pem", "https://host/device.pem"] {
            entry["certificate"] = serde_json::json!(name);
            save(serde_json::json!([entry]));
            assert!(matches!(
                crate::Scanner::set_airscan_trust(&config),
                Err(NetworkError::Trust)
            ));
        }
    }
}
