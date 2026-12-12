use std::{
    io::{BufWriter, Write},
    path::Path,
};

use image::{DynamicImage, ImageFormat, codecs::jpeg::JpegEncoder};

use super::{pdf, tiff};
use crate::document::{DocumentError, Page, over_white};

const JPEG_QUALITY: u8 = 94;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportFormat {
    #[default]
    Pdf,
    Tiff,
    Png,
    Jpeg,
}

impl ExportFormat {
    pub const ALL: [Self; 4] = [Self::Pdf, Self::Tiff, Self::Png, Self::Jpeg];

    pub fn is_multipage(self) -> bool {
        matches!(self, Self::Pdf | Self::Tiff)
    }

    /// Returns the format label for the interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Tiff => "TIFF",
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
        }
    }

    /// Returns the default filename extension.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Tiff => "tiff",
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    /// Writes a complete export before replacing the destination.
    pub fn write(self, pages: &[Page], destination: &Path) -> Result<(), DocumentError> {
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
                Self::Pdf => writer
                    .write_all(&pdf::render(pages)?)
                    .map_err(DocumentError::Write)?,
                Self::Tiff => tiff::write(pages, &mut writer)?,
                Self::Png => page
                    .render()?
                    .write_to(&mut writer, ImageFormat::Png)
                    .map_err(DocumentError::Encode)?,
                Self::Jpeg => encode_jpeg(&page.render()?, &mut writer)?,
            }
            writer.flush().map_err(DocumentError::Write)?;
        }
        temporary
            .as_file()
            .sync_all()
            .map_err(DocumentError::Write)?;
        temporary
            .persist(destination)
            .map_err(|error| DocumentError::Write(error.error))?;
        Ok(())
    }
}

pub(super) fn encode_jpeg(image: &DynamicImage, writer: impl Write) -> Result<(), DocumentError> {
    let rgb = image.to_rgba8();
    let flattened = image::RgbImage::from_fn(rgb.width(), rgb.height(), |x, y| {
        image::Rgb(over_white(rgb.get_pixel(x, y).0))
    });
    JpegEncoder::new_with_quality(writer, JPEG_QUALITY)
        .encode_image(&flattened)
        .map_err(DocumentError::Encode)
}
