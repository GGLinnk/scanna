//! Windows OCR for applications with package identity and installed language support.

use super::Word;
use crate::DocumentError;
use image::RgbImage;
use windows::{
    ApplicationModel::Package,
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

struct Runtime;

impl Drop for Runtime {
    fn drop(&mut self) {
        // Only a successful RoInitialize creates this owner on the calling thread.
        unsafe { RoUninitialize() };
    }
}

pub(super) fn read(image: &RgbImage, language: &str) -> Result<Vec<Vec<Word>>, DocumentError> {
    // Recognition runs on the document worker and releases WinRT after its objects.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
    let _runtime = Runtime;
    Package::Current().map_err(|_| DocumentError::RecognitionUnavailable)?;
    let engine = if language.trim().is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages()?
    } else {
        let lang = Language::CreateLanguage(&HSTRING::from(language))?;
        if !OcrEngine::IsLanguageSupported(&lang)? {
            return Err(DocumentError::RecognitionUnavailable);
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
