use super::{PackageError, content_type, logo};
use crate::windows_runtime::WindowsRuntime;
use std::{collections::BTreeMap, mem::ManuallyDrop};
use windows::{
    Win32::{
        Storage::Packaging::Appx::{
            APPX_COMPRESSION_OPTION_NORMAL, APPX_PACKAGE_SETTINGS, AppxFactory, IAppxFactory,
            IAppxPackageWriter,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, CoCreateInstance, CreateUri, IStream, STREAM_SEEK_SET,
            Uri_CREATE_CANONICALIZE,
        },
        UI::Shell::SHCreateMemStream,
    },
    core::{HSTRING, w},
};

const BLOCK: u32 = 64 * 1024;

fn stream(bytes: &[u8]) -> Result<IStream, PackageError> {
    u32::try_from(bytes.len()).map_err(|_| PackageError::StreamSize)?;
    // The shell copies the supplied slice into a stream with a 32-bit length.
    unsafe { SHCreateMemStream(Some(bytes)) }.ok_or(PackageError::Memory)
}

fn add(
    writer: &IAppxPackageWriter,
    name: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<(), PackageError> {
    let source = stream(bytes)?;
    let path = HSTRING::from(name.replace('/', "\\"));
    let mime = HSTRING::from(mime);
    // The writer consumes each named stream synchronously within this apartment.
    unsafe { writer.AddPayloadFile(&path, &mime, APPX_COMPRESSION_OPTION_NORMAL, &source) }?;
    Ok(())
}

pub(super) fn build(
    manifest: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>, PackageError> {
    let _runtime = WindowsRuntime::initialize()?;
    // The runtime outlives the factory, URI and streams on this thread.
    let factory: IAppxFactory =
        unsafe { CoCreateInstance(&AppxFactory, None, CLSCTX_INPROC_SERVER) }?;
    // The URI is a static, null-terminated SHA-256 algorithm identifier.
    let hash = unsafe {
        CreateUri(
            w!("http://www.w3.org/2001/04/xmlenc#sha256"),
            Uri_CREATE_CANONICALIZE,
            None,
        )
    }?;
    let output = stream(&[])?;
    let settings = APPX_PACKAGE_SETTINGS {
        forceZip32: false.into(),
        hashMethod: ManuallyDrop::new(Some(hash)),
    };
    // Windows takes its own reference to the hash algorithm during this call.
    let writer = unsafe { factory.CreatePackageWriter(&output, &settings) };
    drop(ManuallyDrop::into_inner(settings.hashMethod));
    let writer = writer?;
    for (name, data) in files {
        add(&writer, name, content_type(name)?, data)?;
    }
    for (name, size) in logo::ASSETS {
        add(&writer, name, "image/png", &logo::png(size)?)?;
    }
    let xml = stream(manifest.as_bytes())?;
    // Close once with the complete manifest before reopening the same memory stream.
    unsafe { writer.Close(&xml) }?;
    drop(writer);
    // Both seeks target the start of the live stream, after each consumer releases it.
    unsafe {
        output.Seek(0, STREAM_SEEK_SET, None)?;
        factory.CreatePackageReader(&output)?.GetManifest()?;
        output.Seek(0, STREAM_SEEK_SET, None)?;
    }
    let mut result = Vec::new();
    let mut buffer = vec![0u8; BLOCK as usize];
    loop {
        let mut read = 0;
        // The destination owns BLOCK writable bytes and Read reports the initialized prefix.
        unsafe { output.Read(buffer.as_mut_ptr().cast(), BLOCK, Some(&mut read)) }.ok()?;
        if read == 0 {
            return Ok(result);
        }
        result.extend_from_slice(&buffer[..read as usize]);
    }
}
