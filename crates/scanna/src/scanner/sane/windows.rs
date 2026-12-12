//! Load a Windows SANE installation only when the operator explicitly selects it.

use super::ScannerError;
use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};
use std::path::{Component, Path, PathBuf, Prefix};

static LIBRARY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

impl crate::Scanner {
    /// Selects a trusted local SANE DLL for Windows discovery and acquisition.
    ///
    /// # Errors
    ///
    /// Pass an absolute path on a local drive before the first scanner lookup.
    /// The selection cannot be replaced in a running process.
    pub fn set_sane_library(path: &Path) -> Result<(), ScannerError> {
        LIBRARY
            .set(checked_path(path)?)
            .map_err(|_| ScannerError::SanePath)
    }
}
const DEBUG_PREFIX: &str = "SANE_DEBUG_";

pub(in crate::scanner) fn installed() -> bool {
    LIBRARY.get().is_some()
}

pub(super) fn selected() -> Option<&'static Path> {
    LIBRARY.get().map(PathBuf::as_path)
}

fn disk_dll(path: &Path) -> bool {
    path.is_absolute()
        && matches!(
            path.components().next(),
            Some(Component::Prefix(prefix))
                if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        )
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
}

fn checked_path(path: &Path) -> Result<PathBuf, ScannerError> {
    if !disk_dll(path) {
        return Err(ScannerError::SanePath);
    }
    let resolved = path.canonicalize().map_err(|_| ScannerError::SanePath)?;
    if !disk_dll(&resolved) || !resolved.is_file() {
        return Err(ScannerError::SanePath);
    }
    Ok(resolved)
}

pub(super) fn load() -> Result<libloading::Library, ScannerError> {
    let path = LIBRARY.get().ok_or(ScannerError::SanePath)?;
    let path = checked_path(path)?;
    // MSYS2 SANE 1.4.0-4 can fault inside sane_init when debug logging is on.
    if std::env::vars_os().any(|(key, _)| {
        key.to_string_lossy()
            .get(..DEBUG_PREFIX.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(DEBUG_PREFIX))
    }) {
        return Err(ScannerError::SaneDebug);
    }
    // The operator supplies a trusted SANE implementation. Resolve imports only
    // beside this DLL or in the Windows system directory.
    unsafe {
        Library::load_with_flags(
            path,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    }
    .map(Into::into)
    .map_err(ScannerError::SaneLibrary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_drive_paths_to_existing_dlls_are_accepted() {
        for name in [
            "libsane-1.dll",
            r".\libsane.dll",
            r"C:relative.dll",
            r"\\server\share\libsane.dll",
            r"\\?\UNC\server\share\libsane.dll",
            r"\\.\pipe\libsane.dll",
        ] {
            assert!(!disk_dll(Path::new(name)));
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("scanner driver.DLL");
        assert!(checked_path(&file).is_err());
        std::fs::write(&file, []).unwrap();
        assert_eq!(checked_path(&file).unwrap(), file.canonicalize().unwrap());
        assert!(checked_path(&std::env::current_exe().unwrap()).is_err());
    }

    #[test]
    #[ignore = "Requires the Windows library fixture prepared by verify_local"]
    fn enumerate_twice_with_an_empty_backend_list() {
        let config = PathBuf::from(std::env::var_os("SANE_CONFIG_DIR").unwrap());
        let dll = std::fs::read_to_string(config.join("library.txt")).unwrap();
        crate::Scanner::set_sane_library(Path::new(&dll)).unwrap();
        let backends = std::fs::read_to_string(config.join("dll.conf")).unwrap();
        assert!(backends.trim().is_empty());
        for _ in 0..2 {
            assert!(super::super::discover().unwrap().is_empty());
        }
    }
}
