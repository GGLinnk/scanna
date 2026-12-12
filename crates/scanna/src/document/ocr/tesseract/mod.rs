//! Interoperate with a user-selected reader through its local TSV interface.

mod defaults;
mod tsv;

use super::{Recognition, Word};
use crate::document::{DocumentError, program};
use image::RgbImage;
use std::{
    io::{self, Read, Seek},
    process::Stdio,
    time::Instant,
};

pub(super) fn valid(settings: &Recognition) -> bool {
    let tags = &settings.language;
    program::valid(&settings.tesseract)
        && tags.len() <= defaults::MAX_LANGUAGE
        && (tags.is_empty()
            || tags.split('+').all(|tag| {
                !tag.is_empty() && tag.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            }))
}

pub(super) fn read(
    pixels: &RgbImage,
    settings: &Recognition,
) -> Result<Vec<Vec<Word>>, DocumentError> {
    let mut image = tempfile::tempfile().map_err(DocumentError::TemporaryFile)?;
    {
        let mut encoder = png::Encoder::new(&mut image, pixels.width(), pixels.height());
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(pixels.as_raw())?;
        writer.finish()?;
    }
    let text = execute(image, settings).map_err(DocumentError::ExternalReader)?;
    tsv::decode(&text, pixels.dimensions()).map_err(DocumentError::ExternalReader)
}

fn execute(mut page: std::fs::File, settings: &Recognition) -> io::Result<String> {
    page.rewind()?;
    let mut result = tempfile::tempfile()?;
    let mut job = program::prepare(&settings.tesseract);
    job.args(["stdin", "stdout"]);
    if !settings.language.is_empty() {
        job.arg("-l").arg(&settings.language);
    }
    // Anonymous files avoid both pipe backpressure and reusable document paths.
    let mut process = job
        .arg("tsv")
        .stdin(page)
        .stdout(result.try_clone()?)
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    loop {
        match process.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(status)) => return Err(io::Error::other(status.to_string())),
            Ok(None) if started.elapsed() < defaults::TIMEOUT => std::thread::sleep(defaults::POLL),
            failure => {
                let _ = process.kill();
                let _ = process.wait();
                return Err(failure
                    .err()
                    .unwrap_or_else(|| io::ErrorKind::TimedOut.into()));
            }
        }
    }
    if result.metadata()?.len() > defaults::READ_LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    result.rewind()?;
    let mut text = String::new();
    result
        .take(defaults::READ_LIMIT)
        .read_to_string(&mut text)?;
    Ok(text)
}
