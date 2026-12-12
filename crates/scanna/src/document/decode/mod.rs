mod density;
mod exif;
mod jpeg;
mod tiff;
mod tiff_metadata;
use tiff_metadata::TiffMetadata;

use std::{
    fs::File,
    io::{BufRead, BufReader, Cursor, Read, Seek},
    ops::ControlFlow,
    path::Path,
};

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

use super::{DocumentError, Page};

// Larger files keep the streaming decode path instead of allocating a second full input.
const JPEG_CACHE_LIMIT: u64 = 64 * 1024 * 1024;

fn is_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0x0a])
        || bytes.starts_with(&[0, 0, 0, 12, 74, 88, 76, 32, 13, 10, 135, 10])
}

fn jxl(reader: impl Read, name: String) -> Result<Page, DocumentError> {
    let mut decoder =
        jxl_oxide::integration::JxlDecoder::new(reader).map_err(DocumentError::Decode)?;
    decoder
        .set_limits(image::Limits::default())
        .map_err(DocumentError::Decode)?;
    Page::from_image(
        DynamicImage::from_decoder(decoder).map_err(DocumentError::Decode)?,
        name,
    )
}

impl Page {
    /// Decodes a single image, preserving safe JPEGs for unedited PDF and JPEG exports.
    ///
    /// # Errors
    ///
    /// Invalid image data and temporary storage failures return a document error.
    pub fn from_encoded(bytes: &[u8], name: String) -> Result<Self, DocumentError> {
        if is_jxl(bytes) {
            return jxl(bytes, name);
        }
        let reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(DocumentError::Read)?;
        let mut metadata = TiffMetadata::default();
        let dpi = match reader.format() {
            Some(ImageFormat::Tiff) => {
                let mut decoder = ::tiff::decoder::Decoder::new(Cursor::new(bytes))?;
                metadata = TiffMetadata::read(&mut decoder);
                density::tiff(&mut decoder)
            }
            Some(ImageFormat::Png) => density::png(Cursor::new(bytes)),
            Some(ImageFormat::Jpeg) => density::jfif(Cursor::new(bytes)),
            _ => None,
        };
        let original =
            (bytes.len() as u64 <= JPEG_CACHE_LIMIT && jpeg::reusable(bytes)).then_some(bytes);
        let mut page = decode_one(reader, name, dpi, original)?;
        metadata.apply(&mut page);
        Ok(page)
    }
}

pub(super) fn visit_encoded<B>(
    bytes: &[u8],
    name: &str,
    mut visit: impl FnMut(Page) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, DocumentError> {
    if matches!(image::guess_format(bytes), Ok(ImageFormat::Tiff)) {
        let decoder = ::tiff::decoder::Decoder::new(Cursor::new(bytes))?;
        if decoder.more_images() {
            return tiff::visit(decoder, name, visit);
        }
    }
    Ok(visit(Page::from_encoded(bytes, name.into())?))
}

pub(super) fn visit<B>(
    path: &Path,
    mut visit: impl FnMut(Page) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, DocumentError> {
    let reader = open(path)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Image".into());

    let Some(format) = reader.format() else {
        let mut input = reader.into_inner();
        let page = if is_jxl(input.fill_buf().map_err(DocumentError::Read)?) {
            jxl(input, name)?
        } else {
            decode_one(ImageReader::new(input), name, None, None)?
        };
        return Ok(visit(page));
    };
    let mut input = reader.into_inner();
    if format == ImageFormat::Jpeg
        && input
            .get_ref()
            .metadata()
            .map_err(DocumentError::Read)?
            .len()
            <= JPEG_CACHE_LIMIT
    {
        let mut bytes = Vec::new();
        (&mut input)
            .take(JPEG_CACHE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(DocumentError::Read)?;
        if bytes.len() as u64 <= JPEG_CACHE_LIMIT {
            return Ok(visit(Page::from_encoded(&bytes, name)?));
        }
        input.rewind().map_err(DocumentError::Read)?;
    }
    let mut metadata = TiffMetadata::default();
    let dpi = match format {
        ImageFormat::Tiff => {
            let mut decoder = ::tiff::decoder::Decoder::new(&mut input)?;
            if decoder.more_images() {
                return tiff::visit(decoder, &name, visit);
            }
            metadata = TiffMetadata::read(&mut decoder);
            density::tiff(&mut decoder)
        }
        ImageFormat::Png => density::png(&mut input),
        ImageFormat::Jpeg => density::jfif(&mut input),
        _ => None,
    };
    input.rewind().map_err(DocumentError::Read)?;
    let mut page = decode_one(ImageReader::with_format(input, format), name, dpi, None)?;
    metadata.apply(&mut page);
    Ok(visit(page))
}

fn open(path: &Path) -> Result<ImageReader<BufReader<File>>, DocumentError> {
    ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(DocumentError::Read)
}

fn decode_one<R: BufRead + Seek>(
    reader: ImageReader<R>,
    name: String,
    mut dpi: Option<[f32; 2]>,
    original: Option<&[u8]>,
) -> Result<Page, DocumentError> {
    let uses_exif = matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::WebP));
    let mut decoder = reader.into_decoder().map_err(DocumentError::Decode)?;
    if uses_exif && let Some(metadata) = decoder.exif_metadata().map_err(DocumentError::Decode)? {
        dpi = exif::dpi(&metadata).or(dpi);
    }
    let orientation = decoder.orientation().map_err(DocumentError::Decode)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(DocumentError::Decode)?;
    image.apply_orientation(orientation);
    let mut page = Page::snapshot(image, name, original)?;
    page.set_dpi(density::oriented(dpi, orientation));
    Ok(page)
}
