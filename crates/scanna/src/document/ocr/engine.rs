use super::{ModelPair, OcrPack, TextLayer, Word};
use crate::ModelWorker;
use crate::document::{DocumentError, Page, processing::flatten};
use image::{DynamicImage, RgbImage};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use rten::Model;

const DETECTOR: &[u8] = include_bytes!("../../../assets/ocr/text-detection.onnx");
const RECOGNIZER: &[u8] = include_bytes!("../../../assets/ocr/text-recognition.onnx");
const FULL_TURN: u8 = 4;
const RECOGNITION_EDGE: u32 = 2600;

/// Choice of local text recognition engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum OcrProvider {
    /// Use the bundled offline models on every platform.
    #[default]
    Bundled,
    /// Read separated 5 by 7 capitals and digits without model inference.
    Block,
    /// Use the verified model pair installed for a profile.
    Pack,
    /// Try platform recognition and fall back to the bundled models.
    Automatic,
    /// Require platform recognition in the specified language.
    System,
    /// Use a separately installed Tesseract executable selected by the user.
    Tesseract,
}

/// Preferred engine and optional language tag shared by recognition and export.
#[derive(Clone, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recognition {
    /// Recognition provider.
    pub provider: OcrProvider,
    /// System language tag, Tesseract language list or an empty string for defaults.
    pub language: String,
    /// Absolute path of the trusted executable for optional TSV recognition.
    pub tesseract: std::path::PathBuf,
    /// Exact model pair selected by an installed-pack profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack: Option<Box<OcrPack>>,
}

impl Recognition {
    /// Checks the selected engine's language syntax and any required program path.
    pub fn valid(&self) -> bool {
        if self.provider == OcrProvider::Block {
            return self.language.is_empty();
        }
        if self.provider == OcrProvider::Pack {
            return self.language.is_empty() && self.pack.as_deref().is_some_and(OcrPack::valid);
        }
        if self.provider == OcrProvider::Tesseract {
            return super::tesseract::valid(self);
        }
        self.language.is_empty()
            || (self.language.len() <= 255
                && self.language.split('-').all(|tag| {
                    (1..=8).contains(&tag.len()) && tag.bytes().all(|c| c.is_ascii_alphanumeric())
                }))
    }

    /// Prepares the chosen local text recognition engine.
    ///
    /// # Errors
    ///
    /// Selected models must load successfully and installed copies must match their hashes.
    /// System availability is checked when reading a page.
    pub fn engine(&self) -> Result<LocalOcr, DocumentError> {
        if !self.valid() {
            return Err(DocumentError::InvalidProcessing);
        }
        match self.provider {
            OcrProvider::Block => Ok(LocalOcr(Engine::Block(self.clone()))),
            OcrProvider::Bundled => LocalOcr::bundled(self.clone()),
            OcrProvider::Pack => {
                let pack = self.pack.as_deref().ok_or(DocumentError::InvalidPack)?;
                LocalOcr::from_pair(pack.pair()?, Some(self.clone()))
            }
            OcrProvider::Tesseract => Ok(LocalOcr(Engine::External(self.clone()))),
            _ => Ok(LocalOcr(Engine::System(self.clone()))),
        }
    }
}

enum Engine {
    Block(Recognition),
    Cached(Box<OcrEngine>, Recognition),
    Models(Box<OcrEngine>),
    Worker(Box<ModelPair>, Option<Recognition>),
    System(Recognition),
    External(Recognition),
}

/// Offline text recognition from local models, a selected program or the operating system.
pub struct LocalOcr(Engine);

impl LocalOcr {
    /// Loads the bundled models once for a complete document.
    ///
    /// # Errors
    ///
    /// Model decoding or incompatible inference operators prevent initialization.
    pub fn new() -> Result<Self, DocumentError> {
        Self::bundled(Recognition::default())
    }

    fn bundled(settings: Recognition) -> Result<Self, DocumentError> {
        Ok(Self(Engine::Cached(
            Self::models(
                Model::load_static_slice(DETECTOR)?,
                Model::load_static_slice(RECOGNIZER)?,
            )?,
            settings,
        )))
    }

    /// Loads a pair of compatible local ONNX recognition models.
    ///
    /// # Errors
    ///
    /// Loading fails when a file is missing or the model graph is unsupported.
    pub fn from_files(
        detection: &std::path::Path,
        recognition: &std::path::Path,
    ) -> Result<Self, DocumentError> {
        Self::from_pair(
            ModelPair {
                paths: [detection.to_owned(), recognition.to_owned()],
                hashes: None,
            },
            None,
        )
    }

    pub(super) fn from_pair(
        pair: ModelPair,
        cache: Option<Recognition>,
    ) -> Result<Self, DocumentError> {
        if ModelWorker::enabled() {
            ModelWorker::validate(&pair)?;
            return Ok(Self(Engine::Worker(Box::new(pair), cache)));
        }
        let [detector, recognizer] = pair.load()?;
        let models = Self::models(detector, recognizer)?;
        Ok(Self(match cache {
            Some(settings) => Engine::Cached(models, settings),
            None => Engine::Models(models),
        }))
    }

    /// Uses an alternative pair of compatible detection and recognition models.
    pub fn from_models(detector: Model, recognizer: Model) -> Result<Self, DocumentError> {
        Ok(Self(Engine::Models(Self::models(detector, recognizer)?)))
    }

    fn models(detector: Model, recognizer: Model) -> Result<Box<OcrEngine>, DocumentError> {
        Ok(Box::new(OcrEngine::new(OcrEngineParams {
            detection_model: Some(detector),
            recognition_model: Some(recognizer),
            ..Default::default()
        })?))
    }

    /// Recognizes the active crop, including its current rotation.
    ///
    /// Applied text corrections take precedence over automatic recognition.
    /// Iterate over [Page::output_views] to read all numbered areas.
    pub fn read(&self, page: &Page) -> Result<TextLayer, DocumentError> {
        self.read_rendered(page.active_view(), None)
    }

    /// Reads one text layer per output area in document order, including empty layers.
    ///
    /// Each layer describes its own crop in upright coordinates.
    /// The iterator processes the next view on demand.
    ///
    /// # Errors
    ///
    /// A failed render or recognition returns an error at the affected view.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{AreaIndex, OcrProvider, Page, Recognition};
    ///
    /// let mut page = Page::from_image(image::DynamicImage::new_luma8(100, 40), "Book".into())?;
    /// page.set_areas(&Page::BOOK_SPREAD, AreaIndex(1))?;
    /// let reader = Recognition { provider: OcrProvider::Block, ..Default::default() }.engine()?;
    /// let layers = reader.read_views(&[page]).collect::<Result<Vec<_>, _>>()?;
    /// assert_eq!(layers.len(), 2);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn read_views<'a>(
        &'a self,
        pages: &'a [Page],
    ) -> impl Iterator<Item = Result<TextLayer, DocumentError>> + 'a {
        pages
            .iter()
            .flat_map(Page::output_views)
            .map(|view| self.read(view))
    }

    pub(in crate::document) fn read_rendered(
        &self,
        page: &Page,
        rendered: Option<DynamicImage>,
    ) -> Result<TextLayer, DocumentError> {
        if let Some(layer) = page.corrected_text() {
            return Ok(layer.clone());
        }
        let read = || {
            self.read_image(match rendered {
                Some(image) => image,
                None => page.render()?,
            })
        };
        match &self.0 {
            Engine::Worker(_, Some(settings))
            | Engine::Cached(_, settings)
            | Engine::Block(settings)
            | Engine::System(settings) => page.read_with(settings, read),
            // A custom model or executable can change between calls at the same path.
            Engine::Worker(_, None) | Engine::External(_) | Engine::Models(_) => read(),
        }
    }

    /// Compares the four reading directions without rotating the displayed page.
    pub fn read_image(&self, image: DynamicImage) -> Result<TextLayer, DocumentError> {
        // Downsampling can erase single-pixel strokes on a printed label.
        let image = if !matches!(&self.0, Engine::Block(_))
            && image.width().max(image.height()) > RECOGNITION_EDGE
        {
            image.thumbnail(RECOGNITION_EDGE, RECOGNITION_EDGE)
        } else {
            image
        };
        if let Engine::Worker(pair, _) = &self.0 {
            return Ok(ModelWorker::read(pair, &image)?);
        }
        let pixels = flatten(image);
        if matches!(&self.0, Engine::System(settings) if settings.provider == OcrProvider::Automatic)
        {
            if let Ok(layer) = self.compare(pixels.clone())
                && !layer.lines.is_empty()
            {
                return Ok(layer);
            }
            return Self::new()?.compare(pixels);
        }
        self.compare(pixels)
    }

    fn compare(&self, mut pixels: RgbImage) -> Result<TextLayer, DocumentError> {
        let mut best = TextLayer::default();
        let mut best_score = (0, 0);
        for turns in 0..FULL_TURN {
            if turns != 0 {
                pixels = image::imageops::rotate90(&pixels);
            }
            let (width, height) = pixels.dimensions();
            if width == 0 || height == 0 {
                return Err(DocumentError::InvalidPreviewRegion);
            }
            let lines = match &self.0 {
                Engine::Worker(_, _) => return Err(DocumentError::InvalidProcessing),
                Engine::Block(_) => super::block::read(&pixels),
                Engine::Cached(engine, _) | Engine::Models(engine) => model_lines(engine, &pixels)?,
                Engine::External(settings) => super::tesseract::read(&pixels, settings)?,
                Engine::System(settings) => system_lines(&pixels, &settings.language)?,
            };
            let candidate = TextLayer { turns, lines };
            let mut score = candidate.score(width, height);
            if matches!(&self.0, Engine::Block(_)) {
                // A label can consist of just one digit.
                score.0 += candidate.lines.iter().map(Vec::len).sum::<usize>();
            }
            if turns == 0 || score > best_score {
                best_score = score;
                best = candidate;
            }
        }
        Ok(best)
    }
}

fn model_lines(engine: &OcrEngine, pixels: &RgbImage) -> Result<Vec<Vec<Word>>, DocumentError> {
    let (width, height) = pixels.dimensions();
    let source = ImageSource::from_bytes(pixels.as_raw(), (width, height))?;
    let input = engine.prepare_input(source)?;
    let detected = engine.detect_words(&input)?;
    let lines = engine.find_text_lines(&input, &detected);
    let recognized = engine.recognize_text(&input, &lines)?;
    let lines: Vec<Vec<_>> = recognized
        .iter()
        .flatten()
        .map(|line| {
            line.words()
                .filter_map(|word| {
                    let rect = word.bounding_rect();
                    let x = |p: i32| (p as f32 / width as f32).clamp(0., 1.);
                    let y = |p: i32| (p as f32 / height as f32).clamp(0., 1.);
                    if !has_signal(
                        pixels,
                        [rect.left(), rect.top(), rect.right(), rect.bottom()],
                    ) {
                        return None;
                    }
                    Some(Word {
                        text: word.to_string(),
                        bounds: [
                            x(rect.left()),
                            y(rect.top()),
                            x(rect.right()),
                            y(rect.bottom()),
                        ],
                    })
                })
                .collect::<Vec<_>>()
        })
        .filter(|line| !line.is_empty())
        .collect();
    Ok(lines)
}

fn system_lines(pixels: &RgbImage, language: &str) -> Result<Vec<Vec<Word>>, DocumentError> {
    #[cfg(any(windows, target_os = "macos"))]
    return super::native::read(pixels, language);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (pixels, language);
        Err(DocumentError::RecognitionUnavailable)
    }
}

// A completely uniform patch has no visible glyph, regardless of word length.
fn has_signal(pixels: &RgbImage, [left, top, right, bottom]: [i32; 4]) -> bool {
    let x = |v: i32| (v.max(0) as u32).min(pixels.width());
    let y = |v: i32| (v.max(0) as u32).min(pixels.height());
    let Some(first) = pixels.get_pixel_checked(x(left), y(top)) else {
        return false;
    };
    (y(top)..y(bottom))
        .any(|row| (x(left)..x(right)).any(|col| pixels.get_pixel(col, row) != first))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uniform_regions_are_rejected_without_dropping_isolated_letters() {
        let mut pixels = RgbImage::from_pixel(120, 80, image::Rgb([250; 3]));
        assert!(!has_signal(&pixels, [-3, 0, 120, 110]));
        assert!(!has_signal(&pixels, [130, 94, 140, 110]));
        pixels.put_pixel(50, 22, image::Rgb([42; 3]));
        assert!(has_signal(&pixels, [49, 15, 51, 32]));
    }
}
