//! Apple Vision recognizes the displayed image without a temporary file.

use super::{SystemOcr, Word};
use crate::DocumentError;
use image::RgbImage;
use objc2::{AnyThread, rc::autoreleasepool};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSRange, NSString};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest};

pub(super) fn languages() -> Result<SystemOcr, DocumentError> {
    if !objc2::available!(macos = 12.0) {
        return Ok(SystemOcr::ManualLanguage);
    }
    autoreleasepool(|_| {
        let request = VNRecognizeTextRequest::new();
        // The request and its retained language list stay in the same autorelease pool.
        let supported = unsafe { request.supportedRecognitionLanguagesAndReturnError() }
            .map_err(|error| DocumentError::Vision(error.to_string()))?;
        let languages = (0..supported.count())
            .map(|index| supported.objectAtIndex(index).to_string())
            .collect();
        Ok(SystemOcr::available(languages))
    })
}

pub(super) fn read(pixels: &RgbImage, language: &str) -> Result<Vec<Vec<Word>>, DocumentError> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, pixels.width(), pixels.height());
        encoder.set_color(png::ColorType::Rgb);
        let mut output = encoder.write_header()?;
        output.write_image_data(pixels.as_raw())?;
        output.finish()?;
    }
    autoreleasepool(|_| {
        let request = VNRecognizeTextRequest::new();
        if !language.trim().is_empty() {
            request.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str(
                language,
            )]));
        }
        request.setUsesLanguageCorrection(true);
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &NSData::with_bytes(&bytes),
            &NSDictionary::new(),
        );
        let requests = NSArray::<VNRequest>::from_slice(&[&request]);
        handler
            .performRequests_error(&requests)
            .map_err(|err| DocumentError::Vision(err.to_string()))?;
        let mut lines = Vec::new();
        if let Some(results) = request.results() {
            for index in 0..results.count() {
                let row = results.objectAtIndex(index);
                let Some(candidate) = row.topCandidates(1).firstObject() else {
                    continue;
                };
                let text = candidate.string().to_string();
                if text.trim().is_empty() {
                    continue;
                }
                // Vision supplies a normalized lower-left rectangle valid for the retained observation.
                let rect = unsafe { row.boundingBox() };
                let x = rect.origin.x as f32;
                let bottom = 1. - rect.origin.y as f32;
                let top = bottom - rect.size.height as f32;
                let width = rect.size.width as f32;
                let count = text.chars().count().max(1) as f32;
                let mut words = Vec::new();
                let mut start = 0;
                let mut utf16 = 0;
                for token in text.split_inclusive(char::is_whitespace) {
                    let word = token.trim_end();
                    let left = x + start as f32 / count * width;
                    let right = left + word.chars().count() as f32 / count * width;
                    if !word.is_empty() {
                        let range = NSRange::new(utf16, word.encode_utf16().count());
                        // NSRange addresses the original unmodified candidate in UTF-16 units.
                        let bounds = unsafe { candidate.boundingBoxForRange_error(range) }
                            .ok()
                            .map(|hit| {
                                // The observation remains retained for the whole conversion.
                                let rect = unsafe { hit.boundingBox() };
                                let left = rect.origin.x as f32;
                                let base = 1. - rect.origin.y as f32;
                                [
                                    left,
                                    base - rect.size.height as f32,
                                    left + rect.size.width as f32,
                                    base,
                                ]
                            })
                            .filter(|b| b[2] > b[0] && b[3] > b[1])
                            .unwrap_or([left, top, right, bottom]);
                        words.push(Word {
                            text: word.to_string(),
                            bounds: bounds.map(|v| v.clamp(0., 1.)),
                        });
                    }
                    start += token.chars().count();
                    utf16 += token.encode_utf16().count();
                }
                if !words.is_empty() {
                    lines.push(words);
                }
            }
        }
        Ok(lines)
    })
}
