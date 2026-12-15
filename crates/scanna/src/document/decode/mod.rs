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

pub(crate) fn raster_bytes([width, height]: [u32; 2], color: image::ColorType) -> u64 {
    let pixels = u64::from(width) * u64::from(height);
    pixels.saturating_mul(u64::from(color.bytes_per_pixel()))
}

fn is_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0x0a])
        || bytes.starts_with(&[0, 0, 0, 12, 74, 88, 76, 32, 13, 10, 135, 10])
}

fn jxl<E: From<DocumentError>>(
    reader: impl Read,
    name: String,
    check: impl Fn(u64) -> Result<(), E>,
) -> Result<Page, E> {
    let mut decoder =
        jxl_oxide::integration::JxlDecoder::new(reader).map_err(DocumentError::Decode)?;
    decoder
        .set_limits(image::Limits::default())
        .map_err(DocumentError::Decode)?;
    check(decoder.total_bytes())?;
    Ok(Page::from_image(
        DynamicImage::from_decoder(decoder).map_err(DocumentError::Decode)?,
        name,
    )?)
}

impl Page {
    /// Decodes a single image, preserving safe JPEGs for unedited PDF and JPEG exports.
    ///
    /// # Errors
    ///
    /// Invalid image data and temporary storage failures return a document error.
    pub fn from_encoded(bytes: &[u8], name: String) -> Result<Self, DocumentError> {
        Self::from_encoded_checked(bytes, name, |_| Ok(()))
    }

    pub(crate) fn from_encoded_checked<E: From<DocumentError>>(
        bytes: &[u8],
        name: String,
        check: impl Fn(u64) -> Result<(), E>,
    ) -> Result<Self, E> {
        if is_jxl(bytes) {
            return jxl(bytes, name, check);
        }
        let reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(DocumentError::Read)?;
        let mut metadata = TiffMetadata::default();
        let dpi = match reader.format() {
            Some(ImageFormat::Tiff) => {
                let mut decoder = ::tiff::decoder::Decoder::new(Cursor::new(bytes))
                    .map_err(DocumentError::from)?;
                metadata = TiffMetadata::read(&mut decoder);
                density::tiff(&mut decoder)
            }
            Some(ImageFormat::Png) => density::png(Cursor::new(bytes)),
            Some(ImageFormat::Jpeg) => density::jfif(Cursor::new(bytes)),
            _ => None,
        };
        let original =
            (bytes.len() as u64 <= JPEG_CACHE_LIMIT && jpeg::reusable(bytes)).then_some(bytes);
        let mut page = decode_one(reader, name, dpi, original, check)?;
        metadata.apply(&mut page);
        Ok(page)
    }
}

pub(crate) fn visit_encoded<B, E: From<DocumentError>>(
    bytes: &[u8],
    name: &str,
    check: impl Fn(u64) -> Result<(), E>,
    mut visit: impl FnMut(Page) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, E> {
    if matches!(image::guess_format(bytes), Ok(ImageFormat::Tiff)) {
        let decoder =
            ::tiff::decoder::Decoder::new(Cursor::new(bytes)).map_err(DocumentError::from)?;
        if decoder.more_images() {
            return tiff::visit(decoder, name, check, visit);
        }
    }
    Ok(visit(Page::from_encoded_checked(
        bytes,
        name.into(),
        check,
    )?))
}

pub(crate) fn visit<B, E: From<DocumentError>>(
    path: &Path,
    check: impl Fn(u64) -> Result<(), E>,
    mut visit: impl FnMut(Page) -> ControlFlow<B>,
) -> Result<ControlFlow<B>, E> {
    let reader = open(path)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Image".into());

    let Some(format) = reader.format() else {
        let mut input = reader.into_inner();
        let page = if is_jxl(input.fill_buf().map_err(DocumentError::Read)?) {
            jxl(input, name, check)?
        } else {
            decode_one(ImageReader::new(input), name, None, None, check)?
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
            return Ok(visit(Page::from_encoded_checked(&bytes, name, check)?));
        }
        input.rewind().map_err(DocumentError::Read)?;
    }
    let mut metadata = TiffMetadata::default();
    let dpi = match format {
        ImageFormat::Tiff => {
            let mut decoder =
                ::tiff::decoder::Decoder::new(&mut input).map_err(DocumentError::from)?;
            if decoder.more_images() {
                return tiff::visit(decoder, &name, check, visit);
            }
            metadata = TiffMetadata::read(&mut decoder);
            density::tiff(&mut decoder)
        }
        ImageFormat::Png => density::png(&mut input),
        ImageFormat::Jpeg => density::jfif(&mut input),
        _ => None,
    };
    input.rewind().map_err(DocumentError::Read)?;
    let mut page = decode_one(
        ImageReader::with_format(input, format),
        name,
        dpi,
        None,
        check,
    )?;
    metadata.apply(&mut page);
    Ok(visit(page))
}

fn open(path: &Path) -> Result<ImageReader<BufReader<File>>, DocumentError> {
    ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(DocumentError::Read)
}

fn decode_one<R: BufRead + Seek, E: From<DocumentError>>(
    reader: ImageReader<R>,
    name: String,
    mut dpi: Option<[f32; 2]>,
    original: Option<&[u8]>,
    check: impl Fn(u64) -> Result<(), E>,
) -> Result<Page, E> {
    let uses_exif = matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::WebP));
    let mut decoder = reader.into_decoder().map_err(DocumentError::Decode)?;
    // The decoder reports its output layout, including expanded palette and packed samples.
    check(decoder.total_bytes())?;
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
