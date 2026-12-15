use std::io;

/// Failures while importing, editing, recognizing or exporting a page.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// Password protection requires a PDF and a nonempty password within the PDF limit.
    #[error("Choose PDF output and a password of 1 to 127 UTF-8 bytes after normalization")]
    InvalidPassword,
    /// A protected job would also write unprotected files.
    #[error(
        "Choose only PDF output and disable extra copies and contact sheets for protected batches"
    )]
    UnprotectedCopies,
    /// Capture groups can only be recorded in TIFF page copies.
    #[error("Choose TIFF for page copies that include group names")]
    PageGroupFormat,
    /// The caller's page copy callback panicked after publication.
    #[error("The page copy observer stopped after a file was saved")]
    PageCopyObserver,
    /// The operating system could not supply a random PDF key.
    #[error("Could not generate an encryption key")]
    Random(#[from] getrandom::Error),
    /// The PDF security handler could not protect the document.
    #[error("Could not protect this PDF")]
    Protection(#[from] lopdf::Error),
    /// System recognition or the requested language is unavailable.
    #[error(
        "System recognition is unavailable. Check package identity and language support or use the bundled engine"
    )]
    RecognitionUnavailable,
    /// A separately installed recognizer could not read this page.
    #[error("The selected text reader failed. Check its executable and language packs")]
    ExternalReader(#[source] io::Error),
    /// A portable Windows executable cannot use the system reader.
    #[cfg(windows)]
    #[error(
        "Windows OCR needs a packaged Scanna app. Use Bundled or Automatic in the portable build"
    )]
    OcrPackageRequired,
    /// The selected language tag has no matching Windows recognizer.
    #[cfg(windows)]
    #[error("Windows OCR cannot read {0}. Choose an installed language from ocr-languages")]
    OcrLanguage(String),
    /// Windows failed to run its text recognizer.
    #[cfg(windows)]
    #[error("Windows text recognition failed")]
    WindowsOcr(#[from] windows::core::Error),
    /// Vision failed to recognize a page.
    #[cfg(target_os = "macos")]
    #[error("Apple Vision text recognition failed: {0}")]
    Vision(String),
    /// A recognition model or its installation record could not be read or written.
    #[error("Cannot access the installed text recognition models")]
    ModelStorage(#[source] io::Error),
    /// The installed pair is missing required fields or a model no longer matches its digest.
    #[error("Invalid OCR model pack. Install a matching detector and recognizer again")]
    InvalidPack,
    /// An isolated local model worker failed.
    #[error(transparent)]
    Worker(#[from] crate::WorkerError),
    /// An OCR model could not be loaded.
    #[error("Could not load a local text recognition model")]
    Model(#[from] rten::LoadError),
    /// OCR could not interpret the supplied pixel buffer.
    #[error("Could not prepare image pixels for recognition")]
    RecognitionInput(#[from] ocrs::ImageSourceError),
    /// Local text inference failed.
    #[error("Text recognition failed")]
    Recognition(#[from] ocrs::OcrError),
    /// A user-selected local naming service failed.
    #[error("Could not suggest a document name")]
    Naming(#[from] crate::workflow::ModelError),
    /// The output directory or filename template is invalid.
    #[error("Choose a destination directory and a valid filename template")]
    InvalidDestination,
    /// A reviewed file was removed or changed before the final save.
    #[error("The destination changed before the export finished at {0}")]
    DestinationChanged(std::path::PathBuf),
    /// The selected file cannot be checked for replacement.
    #[error("Cannot check the existing file at {path}")]
    InspectDestination {
        /// Destination selected for replacement.
        path: std::path::PathBuf,
        /// File access or type error.
        #[source]
        reason: io::Error,
    },
    /// No encoder matches the destination extension.
    #[error("Unsupported export extension")]
    UnsupportedExtension,
    /// A scanner color profile could not be opened or read.
    #[error("Cannot read the scanner color profile")]
    ReadCalibration(#[source] io::Error),
    /// The patch readings or the correction matrix do not describe a usable transform.
    #[error("Choose a valid RGB matrix or at least four independent color patches")]
    InvalidCalibration,
    /// A numbered contact sheet has invalid dimensions, numbering or too many pages.
    #[error("Choose a contact sheet with 1 to 10 columns and 1 to 12 rows and valid page numbers")]
    ContactSheet,
    /// A processing parameter lies outside its accepted range.
    #[error("Processing settings are outside their supported range")]
    InvalidProcessing,
    /// Reading a source or inspecting the destination failed.
    #[error("Could not read the image")]
    Read(#[source] io::Error),
    /// Image decoding failed.
    #[error("Could not decode the image")]
    Decode(#[source] image::ImageError),
    /// A TIFF directory or strip could not be read.
    #[error("Could not decode the TIFF")]
    DecodeTiff(#[from] tiff::TiffError),
    /// The TIFF decoder encountered an unsupported sample layout.
    #[error("This TIFF page uses an unsupported pixel format ({0:?})")]
    TiffColor(tiff::ColorType),
    /// TIFF encoding failed.
    #[error("Could not encode the TIFF")]
    EncodeTiff(#[source] tiff::TiffError),
    /// The number of TIFF samples disagrees with the image dimensions.
    #[error("The TIFF pixel data does not match the page dimensions")]
    TiffDimensions,
    /// An image encoder rejected the page.
    #[error("Could not encode the image")]
    Encode(#[source] image::ImageError),
    /// A pixel rectangle does not fit the active page.
    #[error("Crop {bounds:?} is outside the visible page {size:?}")]
    InvalidCrop {
        /// Requested origin and size in pixels.
        bounds: [u32; 4],
        /// Available pixel dimensions.
        size: [u32; 2],
    },
    /// A crop or a display region has no usable area.
    #[error("The preview region must cover part of the page and have a positive display size")]
    InvalidPreviewRegion,
    /// Creating a private snapshot or staging file failed.
    #[error("Could not create a temporary file")]
    TemporaryFile(#[source] io::Error),
    /// PNG encoding or metadata output failed.
    #[error("Could not encode the PNG")]
    EncodePng(#[from] png::EncodingError),
    /// JPEG XL encoding failed.
    #[error("Could not encode the JPEG XL image")]
    EncodeJxl(#[from] zune_jpegxl::JxlEncodeErrors),
    /// The rendered sample layout has no JPEG XL representation.
    #[error("Unsupported JPEG XL sample layout ({0:?})")]
    JxlColor(image::ColorType),
    /// JPEG XL encoding at a selected quality or with 16-bit grayscale alpha failed.
    #[error("Could not encode the JPEG XL image at the requested quality")]
    EncodeJxlAtQuality(#[from] oxideav_jpegxl::JxlError),
    /// Writing or committing the destination failed.
    #[error("Could not write the export")]
    Write(#[source] io::Error),
    /// A trusted program could not process a committed file.
    #[error("Saved {file}, but the post-save program failed")]
    AfterSave {
        /// Successfully committed path.
        file: std::path::PathBuf,
        /// Operating system error or unsuccessful exit status.
        #[source]
        reason: io::Error,
    },
    /// The output selection is empty.
    #[error("Add at least one page before exporting")]
    EmptyExport,
    /// A physical sheet exceeds the supported PDF dimensions.
    #[error("The PDF page size must be positive and no larger than 5080 mm per side")]
    PdfSheetSize,
    /// A single-image encoder received multiple pages.
    #[error("Select one page to export as an image")]
    SelectPage,
}
