mod error;

use super::Page;
pub use error::PageSelectionError;
use std::{ops::Range, str::FromStr};

/// A comma-separated list of one-based page numbers and inclusive ranges.
///
/// Overlapping ranges and duplicates select each page once in document order.
/// Parsing stores intervals without expanding the numbers.
/// Validate against the current pages before changing the selection.
///
/// # Examples
///
/// ```
/// use scanna::{Page, PageSelection};
///
/// let page = Page::from_image(image::DynamicImage::new_rgb8(24, 12), "Cover".into())?;
/// let pages = vec![page; 5];
/// let choice: PageSelection = "4-5, 1, 3-4".parse()?;
/// assert!(choice.indices(&pages)?.eq([0, 2, 3, 4]));
/// assert!(choice.indices(&pages[..4]).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSelection(Vec<Range<usize>>);

impl FromStr for PageSelection {
    type Err = PageSelectionError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut spans = Vec::new();
        for entry in value.split(',') {
            let (start, end) = entry.split_once('-').unwrap_or((entry, entry));
            let first = number(start)?;
            let last = number(end)?;
            if last < first {
                return Err(PageSelectionError::Descending);
            }
            spans.push(first - 1..last);
        }
        spans.sort_unstable_by_key(|span| span.start);
        // Keep the earlier interval and merge both overlaps and adjacent pages.
        spans.dedup_by(|later, earlier| {
            if later.start > earlier.end {
                return false;
            }
            earlier.end = earlier.end.max(later.end);
            true
        });
        Ok(Self(spans))
    }
}

fn number(value: &str) -> Result<usize, PageSelectionError> {
    let value = value.trim();
    if !value.bytes().all(|digit| digit.is_ascii_digit()) {
        return Err(PageSelectionError::InvalidEntry);
    }
    value
        .parse::<usize>()
        .ok()
        .filter(|&n| n > 0)
        .ok_or(PageSelectionError::InvalidEntry)
}

impl PageSelection {
    /// Returns unique zero-based positions in document order.
    ///
    /// The full selection is checked before the first position becomes available.
    ///
    /// # Errors
    ///
    /// Returns an error when the document is empty or a requested page is missing.
    pub fn indices<'a>(
        &'a self,
        pages: &[Page],
    ) -> Result<impl Iterator<Item = usize> + use<'a>, PageSelectionError> {
        if pages.is_empty() {
            return Err(PageSelectionError::EmptyDocument);
        }
        if self.0.last().is_some_and(|span| span.end > pages.len()) {
            return Err(PageSelectionError::OutOfBounds { count: pages.len() });
        }
        Ok(self.0.iter().cloned().flatten())
    }

    /// Keeps the listed pages in place, preserving their order and metadata.
    ///
    /// # Errors
    ///
    /// Returns an error without changing the pages if the selection does not fit.
    pub fn retain(&self, pages: &mut Vec<Page>) -> Result<(), PageSelectionError> {
        let mut positions = self.indices(pages)?.peekable();
        let mut index = 0;
        pages.retain(|_| {
            let keep = positions.next_if_eq(&index).is_some();
            index += 1;
            keep
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_adjacent_and_overlapping_entries_in_document_order() {
        let page = Page::from_image(image::DynamicImage::new_rgb8(8, 8), "Test".into()).unwrap();
        let pages = vec![page; 9];
        let choice: PageSelection = " 9, 3 - 5, 4-6, 8, 1, 3, 8-8 ".parse().unwrap();
        assert_eq!(choice.0, [0..1, 2..6, 7..9]);
        assert!(choice.indices(&pages).unwrap().eq([0, 2, 3, 4, 5, 7, 8]));
        assert!(matches!(
            choice.indices(&pages[..8]),
            Err(PageSelectionError::OutOfBounds { count: 8 })
        ));
        assert!(choice.indices(&pages).unwrap().eq([0, 2, 3, 4, 5, 7, 8]));
    }

    #[test]
    fn rejects_invalid_entries_without_accepting_a_partial_list() {
        for input in [
            "", " ", ",2", "1,", "1,,2", "0", "1, 0", "1.5", "+2", "1-", "-2", "1--2", "1-2-3",
            "2 4", "1,3-2", "1,all",
        ] {
            assert!(input.parse::<PageSelection>().is_err(), "{input}");
        }
        assert!(
            format!("1,{}0", usize::MAX)
                .parse::<PageSelection>()
                .is_err()
        );
    }

    #[test]
    fn invalid_selection_preserves_every_original_page() {
        let mut pages: Vec<_> = ["North", "South", "East", "West"]
            .into_iter()
            .map(|name| Page::from_image(image::DynamicImage::new_rgb8(8, 8), name.into()).unwrap())
            .collect();
        let names = |pages: &[Page]| {
            pages
                .iter()
                .map(|p| p.name().to_owned())
                .collect::<Vec<_>>()
        };
        let original = names(&pages);
        let invalid: PageSelection = "1, 3-5".parse().unwrap();
        assert!(invalid.retain(&mut pages).is_err());
        assert_eq!(names(&pages), original);
        let selected: PageSelection = "4,1,3-4".parse().unwrap();
        selected.retain(&mut pages).unwrap();
        assert_eq!(names(&pages), ["North", "East", "West"]);
    }

    #[test]
    fn bounds_are_checked_before_expansion() {
        let page = Page::from_image(image::DynamicImage::new_rgb8(8, 8), "Test".into()).unwrap();
        let value = format!("1-{},2,3", usize::MAX);
        let choice: PageSelection = value.parse().unwrap();
        assert!(matches!(
            choice.indices(&[]),
            Err(PageSelectionError::EmptyDocument)
        ));
        assert!(matches!(
            choice.indices(&[page]),
            Err(PageSelectionError::OutOfBounds { count: 1 })
        ));
    }
}
