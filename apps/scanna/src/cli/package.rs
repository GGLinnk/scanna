//! Package an existing native executable without running external archive tools.

use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Write, path::Path};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const MANUAL: &[u8] = include_bytes!("../../../../README.md");
const LICENSE: &[u8] = include_bytes!("../../../../LICENSE");
const MODELS: &[u8] = include_bytes!("../../../../crates/scanna/assets/ocr/NOTICE");

pub(super) fn write(output: &Path, companion: Option<&Path>) -> Result<()> {
    ensure!(
        output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip")),
        "Choose a ZIP destination"
    );
    ensure!(!output.try_exists()?, "The destination already exists");
    let executable = std::env::current_exe()?;
    let directory = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    let mut archive = ZipWriter::new(temporary.as_file_mut());
    let desktop = cfg!(feature = "desktop");
    let mut entries = vec![(&*executable, desktop)];
    if let Some(other) = companion {
        ensure!(
            other.is_file() && other.canonicalize()? != executable.canonicalize()?,
            "Choose a separate executable for the other build"
        );
        entries.push((other, !desktop));
    }
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(2));
    for (path, gui) in entries {
        let name = if gui { "scanna" } else { "scanna-cli" };
        let mut source = File::open(path).with_context(|| path.display().to_string())?;
        ensure!(
            source.metadata()?.is_file() && source.metadata()?.len() > 0,
            "Empty or invalid executable"
        );
        archive.start_file(
            format!("Scanna/{name}{}", std::env::consts::EXE_SUFFIX),
            options.unix_permissions(0o755),
        )?;
        std::io::copy(&mut source, &mut archive)?;
    }
    let manifest = serde_json::to_vec_pretty(&serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        "desktop": desktop || companion.is_some(),
        "console": !desktop || companion.is_some(),
    }))?;
    for (name, data) in [
        ("README.md", MANUAL),
        ("LICENSE", LICENSE),
        ("OCR-NOTICE.txt", MODELS),
        ("build.json", manifest.as_slice()),
    ] {
        archive.start_file(format!("Scanna/{name}"), options.unix_permissions(0o644))?;
        archive.write_all(data)?;
    }
    archive.finish()?.sync_all()?;
    temporary
        .persist_noclobber(output)
        .map_err(|error| error.error)?;
    println!("{}", output.display());
    Ok(())
}
