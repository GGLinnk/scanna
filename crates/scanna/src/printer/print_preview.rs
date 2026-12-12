use super::PrintPage;
use crate::{
    AreaIndex, DocumentError, ExportFormat, ExportSettings, Page, PageNumber, PageSelection,
    PageSelectionError,
};
use std::path::Path;

/// The content of one copy before the printer applies paper, margins and scaling.
///
/// The preview borrows the document and never opens a printer.
/// Each source contributes all its numbered areas in order.
///
/// # Examples
///
/// ```
/// use scanna::{AreaIndex, Page, PrintPreview};
///
/// let mut page = Page::from_image(image::DynamicImage::new_luma8(9, 6), "Book".into())?;
/// page.set_areas(&Page::BOOK_SPREAD, AreaIndex(1))?;
/// let document = [page];
/// let preview = PrintPreview::select(&document, &"1, 1".parse()?)?;
/// assert_eq!(preview.views().len(), 2);
/// assert_eq!(preview.views()[0].page.dimensions(), [5, 6]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct PrintPreview<'a> {
    views: Vec<PrintPage<'a>>,
}

impl<'a> PrintPreview<'a> {
    /// Includes every source in document order.
    ///
    /// # Errors
    ///
    /// Returns [PageSelectionError::EmptyDocument] for empty input.
    pub fn all(pages: &'a [Page]) -> Result<Self, PageSelectionError> {
        Self::select(pages, &PageSelection::all(pages)?)
    }

    /// Expands a validated source selection into printable views.
    ///
    /// # Errors
    ///
    /// Empty input or a missing page rejects the whole selection.
    pub fn select(
        pages: &'a [Page],
        selection: &PageSelection,
    ) -> Result<Self, PageSelectionError> {
        let mut views = Vec::new();
        for index in selection.indices(pages)? {
            let source = PageNumber::from_index(index).ok_or(PageSelectionError::InvalidEntry)?;
            let numbered = !pages[index].areas().0.is_empty();
            for (position, page) in pages[index].output_views().iter().enumerate() {
                views.push(PrintPage {
                    source,
                    area: numbered.then_some(AreaIndex(position)),
                    page,
                });
            }
        }
        Ok(Self { views })
    }

    /// Returns the printable views with their source numbers.
    pub fn views(&self) -> &[PrintPage<'a>] {
        &self.views
    }

    /// Shares each view's source snapshot with an independent print job.
    pub fn to_pages(&self) -> Vec<Page> {
        self.views.iter().map(|view| view.page.clone()).collect()
    }

    /// Writes one image-only PDF without replacing an existing file.
    ///
    /// The result uses the same content as a CUPS job, optionally protected by a password.
    /// No post-save program runs.
    ///
    /// # Errors
    ///
    /// Invalid passwords, rendering failures and storage errors prevent publication.
    pub fn write_pdf(&self, path: &Path, password: Option<&str>) -> Result<(), DocumentError> {
        ExportFormat::Pdf.write_with(
            &self.to_pages(),
            path,
            &ExportSettings::default(),
            false,
            password,
        )
    }
}
