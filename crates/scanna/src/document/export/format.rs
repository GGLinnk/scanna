use std::{
    io::{BufWriter, Write},
    path::Path,
};

use image::{DynamicImage, ImageFormat, codecs::jpeg::JpegEncoder};

use super::{ExportSettings, ExportTarget, pdf, protected, raster, tiff};
use crate::document::{DocumentError, Page, processing::flatten};

/// Destination encoder and text recognition policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ExportFormat {
    /// One image-only PDF document.
    #[default]
    Pdf,
    /// One TIFF with an image directory per page.
    Tiff,
    /// A single lossless PNG image.
    Png,
    /// A single JPEG flattened onto white.
    Jpeg,
    /// PDF with a searchable, invisible OCR layer.
    SearchablePdf,
    /// Plain text recognized locally in page order.
    Text,
    /// A single WebP image.
    WebP,
    /// A single bitmap image.
    Bmp,
    /// A single JPEG XL image with eight or sixteen bits per channel, lossless by default.
    JpegXl,
    /// A single palette-based GIF image.
    Gif,
}

impl ExportFormat {
    /// Maximum raw UTF-8 input size accepted for one PDF opening password.
    pub const PASSWORD_INPUT_LIMIT: usize = super::defaults::MAX_PASSWORD_INPUT;

    /// Formats available to the desktop and command line.
    pub const ALL: [Self; 10] = [
        Self::Pdf,
        Self::SearchablePdf,
        Self::Tiff,
        Self::Png,
        Self::Jpeg,
        Self::Text,
        Self::WebP,
        Self::Bmp,
        Self::Gif,
        Self::JpegXl,
    ];

    /// Maps the destination suffix to an encoder.
    pub fn from_path(path: &Path) -> Result<Self, DocumentError> {
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "pdf" => Ok(Self::Pdf),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "tif" | "tiff" => Ok(Self::Tiff),
            "txt" => Ok(Self::Text),
            "png" => Ok(Self::Png),
            "webp" => Ok(Self::WebP),
            "bmp" => Ok(Self::Bmp),
            "jxl" => Ok(Self::JpegXl),
            "gif" => Ok(Self::Gif),
            _ => Err(DocumentError::UnsupportedExtension),
        }
    }

    /// Whether one file can hold the entire selection.
    pub fn is_multipage(self) -> bool {
        matches!(
            self,
            Self::Pdf | Self::Tiff | Self::Text | Self::SearchablePdf
        )
    }

    /// Returns the format label for the interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Tiff => "TIFF",
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::SearchablePdf => "PDF + OCR",
            Self::Text => "Text",
            Self::WebP => "WebP",
            Self::Bmp => "BMP",
            Self::JpegXl => "JPEG XL",
            Self::Gif => "GIF",
        }
    }

    /// Returns the default filename extension.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Tiff => "tiff",
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::SearchablePdf => "pdf",
            Self::Text => "txt",
            Self::WebP => "webp",
            Self::Bmp => "bmp",
            Self::JpegXl => "jxl",
            Self::Gif => "gif",
        }
    }

    /// Writes a complete export before replacing the destination.
    pub fn write(self, pages: &[Page], destination: &Path) -> Result<(), DocumentError> {
        self.write_with(pages, destination, &ExportSettings::default(), true, None)
    }

    /// Refuses to replace an existing file even when another process wins a save race.
    pub fn write_new(self, pages: &[Page], destination: &Path) -> Result<(), DocumentError> {
        self.write_with(pages, destination, &ExportSettings::default(), false, None)
    }

    /// Checks the password before and after the PDF 2.0 SASLprep normalization step.
    pub fn valid_password(password: &str) -> bool {
        protected::valid(password)
    }

    /// Writes a PDF with an opening password and an optional searchable text layer.
    ///
    /// The password applies only to this export and is never part of a scan profile.
    ///
    /// # Errors
    ///
    /// Non-PDF formats, invalid passwords and encoder failures preserve the previous file.
    pub fn write_protected(
        self,
        pages: &[Page],
        destination: &Path,
        password: &str,
    ) -> Result<(), DocumentError> {
        self.write_with(
            pages,
            destination,
            &ExportSettings::default(),
            true,
            Some(password),
        )
    }

    /// Writes a password-protected PDF only if the destination does not exist.
    ///
    /// # Errors
    ///
    /// Invalid passwords, unsupported formats, encoding errors and file conflicts leave existing files intact.
    pub fn write_protected_new(
        self,
        pages: &[Page],
        destination: &Path,
        password: &str,
    ) -> Result<(), DocumentError> {
        self.write_with(
            pages,
            destination,
            &ExportSettings::default(),
            false,
            Some(password),
        )
    }

    /// Commits the encoded document in the destination directory.
    ///
    /// Numbered areas expand before the format's page count check.
    /// Pass a password only for PDF output and enable replacement only after confirmation.
    ///
    /// # Errors
    ///
    /// Invalid settings, unsupported protection and encoder failures preserve existing files.
    /// A failed post-save program leaves the completed export in place.
    pub fn write_with(
        self,
        pages: &[Page],
        destination: &Path,
        encoding: &ExportSettings,
        replace: bool,
        password: Option<&str>,
    ) -> Result<(), DocumentError> {
        let target = if replace {
            ExportTarget::review(destination)?
        } else {
            ExportTarget::new_file(destination)
        };
        self.write_to(pages, &target, encoding, password)
            .map(|_| ())
    }

    /// Writes to the selected destination and returns the actual file name.
    ///
    /// The destination can require a new file, preserve both copies or check a
    /// previous review. A post-save program receives the final numbered path.
    ///
    /// # Errors
    ///
    /// Invalid settings, encoding errors and failed replacement checks leave
    /// earlier files intact. A post-save failure includes the saved path.
    pub fn write_to(
        self,
        pages: &[Page],
        target: &ExportTarget,
        encoding: &ExportSettings,
        password: Option<&str>,
    ) -> Result<std::path::PathBuf, DocumentError> {
        let staged = self.stage(pages, target.path(), encoding, password)?;
        let saved = target.publish(staged)?;
        super::action::finish(encoding, saved)
    }

    pub(super) fn stage(
        self,
        pages: &[Page],
        destination: &Path,
        encoding: &ExportSettings,
        password: Option<&str>,
    ) -> Result<tempfile::NamedTempFile, DocumentError> {
        if !encoding.valid() {
            return Err(DocumentError::InvalidProcessing);
        }
        if password.is_some_and(|p| {
            !matches!(self, Self::Pdf | Self::SearchablePdf) || !Self::valid_password(p)
        }) {
            return Err(DocumentError::InvalidPassword);
        }
        let views = Page::for_output(pages);
        let pages = views.as_ref();
        let Some(page) = pages.first() else {
            return Err(DocumentError::EmptyExport);
        };
        if !self.is_multipage() && pages.len() != 1 {
            return Err(DocumentError::SelectPage);
        }

        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let temporary =
            tempfile::NamedTempFile::new_in(parent).map_err(DocumentError::TemporaryFile)?;
        {
            let mut writer = BufWriter::new(temporary.as_file());
            match self {
                Self::Text => {
                    let engine = encoding.recognition.engine()?;
                    for (index, page) in pages.iter().enumerate() {
                        if index != 0 {
                            writer.write_all(b"\x0c\n").map_err(DocumentError::Write)?;
                        }
                        writeln!(writer, "{}", engine.read(page)?.text())
                            .map_err(DocumentError::Write)?;
                    }
                }
                Self::Pdf | Self::SearchablePdf => {
                    let engine = (self == Self::SearchablePdf)
                        .then(|| encoding.recognition.engine())
                        .transpose()?;
                    let bytes = pdf::render(pages, engine.as_ref(), encoding.jpeg_quality)?;
                    if let Some(password) = password {
                        protected::write(&bytes, password, &mut writer)?;
                    } else {
                        writer.write_all(&bytes).map_err(DocumentError::Write)?;
                    }
                }
                Self::Tiff => tiff::write(pages, &mut writer)?,
                Self::Png => raster::png(page.render()?, page.dpi(), &mut writer)?,
                Self::JpegXl => raster::jxl(page.render()?, encoding.jpeg_xl_quality, &mut writer)?,
                Self::WebP | Self::Bmp | Self::Gif => page
                    .render()?
                    .write_to(
                        &mut writer,
                        ImageFormat::from_extension(self.extension())
                            .ok_or(DocumentError::UnsupportedExtension)?,
                    )
                    .map_err(DocumentError::Encode)?,
                Self::Jpeg => match page.original_jpeg(encoding.jpeg_quality)? {
                    Some(mut bytes) => {
                        if let Some([x, y]) = page.dpi()
                            && bytes.get(6..11) == Some(b"JFIF\0")
                        {
                            bytes[13] = 1;
                            bytes[14..16].copy_from_slice(&(x.round() as u16).to_be_bytes());
                            bytes[16..18].copy_from_slice(&(y.round() as u16).to_be_bytes());
                        }
                        writer.write_all(&bytes).map_err(DocumentError::Write)?;
                    }
                    None => encode_jpeg(
                        &page.render()?,
                        page.dpi(),
                        encoding.jpeg_quality,
                        &mut writer,
                    )?,
                },
            }
            writer.flush().map_err(DocumentError::Write)?;
        }
        temporary
            .as_file()
            .sync_all()
            .map_err(DocumentError::Write)?;
        Ok(temporary)
    }
}

pub(super) fn encode_jpeg(
    image: &DynamicImage,
    dpi: Option<[f32; 2]>,
    quality: Option<u8>,
    writer: impl Write,
) -> Result<(), DocumentError> {
    let flattened = image
        .as_rgb8()
        .map(std::borrow::Cow::Borrowed)
        .unwrap_or_else(|| std::borrow::Cow::Owned(flatten(image.clone())));
    let mut encoder = JpegEncoder::new_with_quality(
        writer,
        quality.unwrap_or(ExportSettings::DEFAULT_JPEG_QUALITY),
    );
    if let Some([x, y]) = dpi {
        use image::codecs::jpeg::{PixelDensity, PixelDensityUnit};
        encoder.set_pixel_density(PixelDensity {
            density: (x.round() as u16, y.round() as u16),
            unit: PixelDensityUnit::Inches,
        });
    }
    encoder
        .encode_image(flattened.as_ref())
        .map_err(DocumentError::Encode)
}
