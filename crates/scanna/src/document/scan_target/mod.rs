mod error;
pub use error::ScanTargetError;

use super::{Document, Page, PageNumber};

#[derive(Clone, Copy)]
enum Action {
    InsertAfter,
    Rescan,
}

/// An insertion or replacement tied to an original page and its position.
///
/// Capture the target before starting acquisition.
/// Only apply it to a complete, processed batch.
/// Moving the focus does not change the destination.
///
/// # Examples
///
/// ```
/// use scanna::{Document, Page, ScanTarget};
///
/// let make_page = |name: &str| {
///     Page::from_image(image::DynamicImage::new_luma8(8, 8), name.into())
/// };
/// let mut document = Document::default();
/// document.append(vec![make_page("Cover")?, make_page("Receipt")?]);
/// document.assign_group(&[1], "Travel");
/// let target = ScanTarget::rescan(&document, "2".parse()?)?;
/// let replacement = make_page("New scan")?;
/// let saved = target.apply(&mut document, &[replacement])?;
/// assert_eq!(saved[0].group(), Some("Travel"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct ScanTarget {
    number: PageNumber,
    original: Page,
    action: Action,
}

impl ScanTarget {
    fn capture(
        document: &Document,
        number: PageNumber,
        action: Action,
    ) -> Result<Self, ScanTargetError> {
        let original =
            document
                .pages()
                .get(number.index())
                .ok_or(ScanTargetError::MissingPage {
                    count: document.pages().len(),
                })?;
        Ok(Self {
            number,
            original: original.clone(),
            action,
        })
    }

    /// Retains the page after which the next completed batch belongs.
    ///
    /// # Errors
    ///
    /// Returns an error when the requested page is absent.
    pub fn insert_after(document: &Document, number: PageNumber) -> Result<Self, ScanTargetError> {
        Self::capture(document, number, Action::InsertAfter)
    }

    /// Retains the page to replace with a single processed scan.
    ///
    /// # Errors
    ///
    /// Returns an error when the requested page is absent.
    pub fn rescan(document: &Document, number: PageNumber) -> Result<Self, ScanTargetError> {
        Self::capture(document, number, Action::Rescan)
    }

    pub(crate) fn original_group(&self) -> Option<&str> {
        self.original.group()
    }

    /// Reports whether a single replacement is required.
    pub fn is_rescan(&self) -> bool {
        matches!(self.action, Action::Rescan)
    }

    /// Places the completed scans and returns their committed views for filing.
    ///
    /// An insertion keeps the order and groups of the new pages.
    /// A replacement inherits the original sheet side and any assigned group.
    /// The first new page receives focus.
    ///
    /// # Errors
    ///
    /// Rejects an empty batch, multiple replacements or a changed target.
    /// Neither the source pages nor the document change on failure.
    pub fn apply<'a>(
        &self,
        document: &'a mut Document,
        scans: &[Page],
    ) -> Result<&'a [Page], ScanTargetError> {
        let index = self.number.index();
        if document
            .pages()
            .get(index)
            .is_none_or(|page| !page.same_view(&self.original))
        {
            return Err(ScanTargetError::PageChanged);
        }
        let Some(first) = scans.first() else {
            return Err(ScanTargetError::EmptyScan);
        };
        let start = match self.action {
            Action::InsertAfter => {
                document.insert(index + 1, scans.to_vec());
                index + 1
            }
            Action::Rescan => {
                if scans.len() != 1 {
                    return Err(ScanTargetError::MultiplePages { count: scans.len() });
                }
                let mut replacement = first.clone();
                if let Some(side) = self.original.sheet_side() {
                    replacement.set_sheet_side(side);
                }
                if let Some(group) = self.original.group() {
                    replacement.set_group(group);
                }
                document.replace(index, replacement);
                document.select(index);
                index
            }
        };
        Ok(&document.pages()[start..start + scans.len()])
    }
}
