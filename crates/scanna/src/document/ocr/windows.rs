//! Windows OCR for applications with package identity and installed language support.

use super::{SystemOcr, Word};
use crate::{DocumentError, windows_runtime::WindowsRuntime};
use image::RgbImage;
use windows::{
    ApplicationModel::Package,
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::{
        Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName,
    },
    core::HSTRING,
};

fn has_identity() -> Result<bool, DocumentError> {
    let mut length = 0;
    // A null output with a zero capacity queries the name length without allocating a buffer.
    if unsafe { GetCurrentPackageFullName(&mut length, None) } == APPMODEL_ERROR_NO_PACKAGE {
        return Ok(false);
    }
    Package::Current()?;
    Ok(true)
}

pub(super) fn languages() -> Result<SystemOcr, DocumentError> {
    let _runtime = WindowsRuntime::initialize()?;
    if !has_identity()? {
        return Ok(SystemOcr::PackageRequired);
    }
    let installed = OcrEngine::AvailableRecognizerLanguages()?;
    let mut tags = Vec::new();
    for index in 0..installed.Size()? {
        tags.push(installed.GetAt(index)?.LanguageTag()?.to_string_lossy());
    }
    Ok(SystemOcr::available(tags))
}

pub(super) fn read(image: &RgbImage, language: &str) -> Result<Vec<Vec<Word>>, DocumentError> {
    let _runtime = WindowsRuntime::initialize()?;
    if !has_identity()? {
        return Err(DocumentError::OcrPackageRequired);
    }
    let engine = if language.trim().is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages()?
    } else {
        let lang = Language::CreateLanguage(&HSTRING::from(language))?;
        if !OcrEngine::IsLanguageSupported(&lang)? {
            return Err(DocumentError::OcrLanguage(language.into()));
        }
        OcrEngine::TryCreateFromLanguage(&lang)?
    };
    let (width, height) = image.dimensions();
    let pixel_data: Vec<u8> = image
        .pixels()
        .flat_map(|p| [p[2], p[1], p[0], 255])
        .collect();
    let buffer = CryptographicBuffer::CreateFromByteArray(&pixel_data)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
    )?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let mut lines = Vec::new();
    let x = |n: f32| (n / width as f32).clamp(0., 1.);
    let y = |n: f32| (n / height as f32).clamp(0., 1.);
    for line in result.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            let rect = word.BoundingRect()?;
            words.push(Word {
                text: word.Text()?.to_string_lossy(),
                bounds: [
                    x(rect.X),
                    y(rect.Y),
                    x(rect.X + rect.Width),
                    y(rect.Y + rect.Height),
                ],
            });
        }
        if !words.is_empty() {
            lines.push(words);
        }
    }
    Ok(lines)
}
