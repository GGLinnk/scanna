//! Build unsigned MSIX bytes from verified Scanna files without installing software.

mod error;
mod logo;
mod manifest;
#[cfg(test)]
mod tests;
mod writer;
pub use error::PackageError;

use std::collections::BTreeMap;

const DESKTOP: &str = "Scanna/scanna.exe";
const CONSOLE: &str = "Scanna/scanna-cli.exe";

/// Creates an unsigned MSIX for the calling architecture on a Windows worker thread.
///
/// Pass the certificate subject and the uncompressed entries of a trusted Scanna ZIP.
/// The file names use forward slashes and retain the Scanna directory.
/// The caller controls where to store the result and whether to sign it.
///
/// # Errors
///
/// Returns an error if Windows cannot initialize, a payload file fails validation
/// or the package writer cannot close and reopen the manifest.
pub fn windows_package(
    publisher: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>, PackageError> {
    let manifest = manifest::generate(publisher, files)?;
    writer::build(&manifest, files)
}

fn content_type(name: &str) -> Result<&'static str, PackageError> {
    match name {
        DESKTOP | CONSOLE => Ok("application/octet-stream"),
        "Scanna/build.json" => Ok("application/json"),
        "Scanna/README.md"
        | "Scanna/LICENSE"
        | "Scanna/Inter-OFL.txt"
        | "Scanna/OCR-NOTICE.txt" => Ok("text/plain"),
        _ => Err(PackageError::UnexpectedEntry(name.into())),
    }
}
