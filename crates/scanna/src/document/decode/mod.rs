mod density;
mod exif;
mod tiff;

use std::{
    fs::File,
    io::{BufReader, Seek},
    path::Path,
};

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

use super::{DocumentError, Page};

pub(super) fn append(path: &Path, pages: &mut Vec<Page>) -> Result<(), DocumentError> {
    let reader = open(path)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Image".into());

    let Some(format) = reader.format() else {
        pages.push(decode_one(reader, name, None)?);
        return Ok(());
    };
    let mut input = reader.into_inner();
    let dpi = match format {
        ImageFormat::Tiff => {
            let mut decoder = ::tiff::decoder::Decoder::new(&mut input)?;
            if decoder.more_images() {
                return tiff::append(decoder, &name, pages);
            }
            density::tiff(&mut decoder)
        }
        ImageFormat::Png => density::png(&mut input),
        ImageFormat::Jpeg => density::jfif(&mut input),
        _ => None,
    };
    input.rewind().map_err(DocumentError::Read)?;
    pages.push(decode_one(
        ImageReader::with_format(input, format),
        name,
        dpi,
    )?);
    Ok(())
}

fn open(path: &Path) -> Result<ImageReader<BufReader<File>>, DocumentError> {
    ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(DocumentError::Read)
}

fn decode_one(
    reader: ImageReader<BufReader<File>>,
    name: String,
    mut dpi: Option<[f32; 2]>,
) -> Result<Page, DocumentError> {
    let uses_exif = matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::WebP));
    let mut decoder = reader.into_decoder().map_err(DocumentError::Decode)?;
    if uses_exif && let Some(metadata) = decoder.exif_metadata().map_err(DocumentError::Decode)? {
        dpi = exif::dpi(&metadata).or(dpi);
    }
    let orientation = decoder.orientation().map_err(DocumentError::Decode)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(DocumentError::Decode)?;
    image.apply_orientation(orientation);
    let mut page = Page::from_image(image, name)?;
    page.set_dpi(density::oriented(dpi, orientation));
    Ok(page)
}
