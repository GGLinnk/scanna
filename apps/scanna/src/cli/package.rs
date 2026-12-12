//! Package an existing native executable without running external archive tools.

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

fn copy_and_hash(mut source: impl Read, mut destination: impl Write) -> Result<(u64, String)> {
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let count = source.read(&mut buffer)?;
        if count == 0 {
            return Ok((total, hex::encode(hash.finalize())));
        }
        let block = &buffer[..count];
        destination.write_all(block)?;
        hash.update(block);
        total += count as u64;
    }
}

const MANUAL: &[u8] = include_bytes!("../../../../README.md");
const LICENSE: &[u8] = include_bytes!("../../../../LICENSE");
const TYPEFACE: &[u8] = include_bytes!("../../assets/inter/LICENSE.txt");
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
    let mut binaries = BTreeMap::new();
    for (path, gui) in entries {
        let name = if gui { "scanna" } else { "scanna-cli" };
        let mut source = File::open(path).with_context(|| path.display().to_string())?;
        let before = source.metadata()?;
        ensure!(
            before.is_file() && before.len() > 0,
            "Empty or invalid executable"
        );
        let entry = format!("Scanna/{name}{}", std::env::consts::EXE_SUFFIX);
        archive.start_file(&entry, options.unix_permissions(0o755))?;
        let (bytes, sha256) = copy_and_hash(&mut source, &mut archive)?;
        let after = source.metadata()?;
        ensure!(
            bytes == before.len()
                && bytes == after.len()
                && before.modified()? == after.modified()?,
            "Executable changed while packaging"
        );
        binaries.insert(entry, serde_json::json!({"bytes": bytes, "sha256": sha256}));
    }
    let manifest = serde_json::to_vec_pretty(&serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "binaries": binaries,
        "platform": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        "desktop": desktop || companion.is_some(),
        "console": !desktop || companion.is_some(),
    }))?;
    for (name, data) in [
        ("README.md", MANUAL),
        ("LICENSE", LICENSE),
        ("Inter-OFL.txt", TYPEFACE),
        ("OCR-NOTICE.txt", MODELS),
        ("build.json", manifest.as_slice()),
    ] {
        archive.start_file(format!("Scanna/{name}"), options.unix_permissions(0o644))?;
        archive.write_all(data)?;
    }
    archive.finish()?.sync_all()?;
    temporary.as_file_mut().rewind()?;
    {
        let mut archive = ZipArchive::new(temporary.as_file_mut())?;
        for (entry, expected) in &binaries {
            let (bytes, sha256) = copy_and_hash(archive.by_name(entry)?, std::io::sink())?;
            ensure!(
                expected["bytes"] == bytes && expected["sha256"] == sha256,
                "Archive verification failed for {entry}"
            );
        }
    }
    temporary
        .persist_noclobber(output)
        .map_err(|error| error.error)?;
    println!("{}", output.display());
    Ok(())
}
