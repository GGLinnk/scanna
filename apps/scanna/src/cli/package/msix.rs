//! Verify every portable entry again after Windows creates the unsigned package.

use super::copy_and_hash;
use anyhow::{Result, ensure};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, Write},
};
use zip::ZipArchive;

pub(super) fn write(destination: &mut File, portable: File, publisher: &str) -> Result<()> {
    let mut archive = ZipArchive::new(portable)?;
    let mut files = BTreeMap::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let mut data = Vec::new();
        entry.read_to_end(&mut data)?;
        files.insert(entry.name()?.into_owned(), data);
    }
    destination.write_all(&scanna::windows_package(publisher, &files)?)?;
    destination.sync_all()?;
    destination.rewind()?;
    let mut package = ZipArchive::new(destination)?;
    for (name, data) in files {
        let expected = copy_and_hash(data.as_slice(), std::io::sink())?;
        let actual = copy_and_hash(package.by_name(&name)?, std::io::sink())?;
        ensure!(actual == expected, "MSIX verification failed for {name}");
    }
    Ok(())
}
