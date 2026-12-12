use std::io;

#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error("Could not load a local text recognition model")]
    Model(#[from] rten::LoadError),
    #[error("Could not prepare image pixels for recognition")]
    RecognitionInput(#[from] ocrs::ImageSourceError),
    #[error("Text recognition failed")]
    Recognition(#[from] ocrs::OcrError),
    #[error("Choose a destination directory and a valid filename template")]
    InvalidDestination,
    #[error("Unsupported export extension")]
    UnsupportedExtension,
    #[error("Processing settings are outside their supported range")]
    InvalidProcessing,
    #[error("Could not read the image")]
    Read(#[source] io::Error),
    #[error("Could not decode the image")]
    Decode(#[source] image::ImageError),
    #[error("Could not decode the TIFF")]
    DecodeTiff(#[from] tiff::TiffError),
    #[error("This TIFF page uses an unsupported pixel format ({0:?})")]
    TiffColor(tiff::ColorType),
    #[error("Could not encode the TIFF")]
    EncodeTiff(#[source] tiff::TiffError),
    #[error("The TIFF pixel data does not match the page dimensions")]
    TiffDimensions,
    #[error("Could not encode the image")]
    Encode(#[source] image::ImageError),
    #[error("The preview region must cover part of the page and have a positive display size")]
    InvalidPreviewRegion,
    #[error("Could not create a temporary file")]
    TemporaryFile(#[source] io::Error),
    #[error("Could not write the export")]
    Write(#[source] io::Error),
    #[error("Add at least one page before exporting")]
    EmptyExport,
    #[error("The PDF page size must be positive and no larger than 5080 mm per side")]
    PdfSheetSize,
    #[error("Select one page to export as an image")]
    SelectPage,
}
