mod error;
mod movement;
mod page_number;
mod page_rotation;
mod page_turn;

pub use movement::PageMove;
pub use page_number::PageNumber;
pub use page_rotation::PageRotation;
pub use page_turn::PageTurn;

use super::{Page, SheetSide};
pub use error::PageSelectionError;
use std::{fmt, ops::Range, str::FromStr};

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
        Ok(Self::merge(spans))
    }
}

impl fmt::Display for PageSelection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, span) in self.0.iter().enumerate() {
            if index != 0 {
                formatter.write_str(", ")?;
            }
            write!(formatter, "{}", span.start + 1)?;
            if span.len() > 1 {
                write!(formatter, "-{}", span.end)?;
            }
        }
        Ok(())
    }
}

impl PageSelection {
    /// Converts zero-based page positions to a compact list in document order.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty list or a position without a one-based equivalent.
    ///
    /// # Examples
    ///
    /// ```
    /// let pages = scanna::PageSelection::from_indices([4, 2, 0, 3, 2])?;
    /// assert_eq!(pages.to_string(), "1, 3-5");
    /// # Ok::<(), scanna::PageSelectionError>(())
    /// ```
    pub fn from_indices(
        indices: impl IntoIterator<Item = usize>,
    ) -> Result<Self, PageSelectionError> {
        let mut spans = Vec::new();
        for index in indices {
            let end = index
                .checked_add(1)
                .ok_or(PageSelectionError::InvalidEntry)?;
            spans.push(index..end);
        }
        if spans.is_empty() {
            return Err(PageSelectionError::InvalidEntry);
        }
        Ok(Self::merge(spans))
    }

    /// Selects every page with the given group name, in document order.
    ///
    /// Names are case-sensitive.
    /// Empty and missing names return `None` so clients can keep the previous selection.
    pub fn for_group(pages: &[Page], name: &str) -> Option<Self> {
        let name = name.trim();
        Self::from_indices(
            pages
                .iter()
                .enumerate()
                .filter_map(|(index, page)| (page.group() == Some(name)).then_some(index)),
        )
        .ok()
    }

    fn merge(mut spans: Vec<Range<usize>>) -> Self {
        spans.sort_unstable_by_key(|span| span.start);
        // Keep the earlier interval and merge both overlaps and adjacent pages.
        spans.dedup_by(|later, earlier| {
            if later.start > earlier.end {
                return false;
            }
            earlier.end = earlier.end.max(later.end);
            true
        });
        Self(spans)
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
    /// Selects every page in a nonempty document as one interval.
    ///
    /// The selection keeps its original bounds when more pages are appended.
    ///
    /// # Errors
    ///
    /// An empty document has no printable pages.
    pub fn all(pages: &[Page]) -> Result<Self, PageSelectionError> {
        if pages.is_empty() {
            return Err(PageSelectionError::EmptyDocument);
        }
        Ok(Self(std::iter::once(0..pages.len()).collect()))
    }

    /// Counts distinct pages without expanding any range.
    ///
    /// # Errors
    ///
    /// An empty document or a missing page rejects the whole selection.
    pub fn count(&self, pages: &[Page]) -> Result<usize, PageSelectionError> {
        self.validate_count(pages.len())?;
        Ok(self.0.iter().map(ExactSizeIterator::len).sum())
    }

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
        self.validate_count(pages.len())?;
        Ok(self.0.iter().cloned().flatten())
    }

    fn validate_count(&self, count: usize) -> Result<(), PageSelectionError> {
        if count == 0 {
            return Err(PageSelectionError::EmptyDocument);
        }
        if self.0.last().is_some_and(|span| span.end > count) {
            return Err(PageSelectionError::OutOfBounds { count });
        }
        Ok(())
    }

    /// Checks whether any selected page has a recorded sheet side.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole selection.
    pub fn has_recorded_sides(&self, pages: &[Page]) -> Result<bool, PageSelectionError> {
        Ok(self
            .indices(pages)?
            .any(|index| pages[index].sheet_side().is_some()))
    }

    /// Records a front-first pairing on a stack with no side information.
    ///
    /// Call before removing or moving sides of a known duplex import.
    /// Returns false without changes if any selected page already has a side.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole edit.
    pub fn record_sides(&self, pages: &mut [Page]) -> Result<bool, PageSelectionError> {
        if self.has_recorded_sides(pages)? {
            return Ok(false);
        }
        for (position, index) in self.indices(pages)?.enumerate() {
            pages[index].set_sheet_side(SheetSide::at(position));
        }
        Ok(true)
    }

    /// Lists zero-based indices for one side of the selected sheets.
    ///
    /// When any selected page has a recorded side, only matching recorded
    /// sides qualify. This keeps unrelated inserts out of duplex operations.
    /// Otherwise, treat the selected pages as a front-first stack in document order.
    /// Each page of an unmarked stack must represent one physical side.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole selection.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Page, PageSelection, SheetSide};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 6), "Original".into())?;
    /// let pages = vec![page; 5];
    /// let stack: PageSelection = "2, 4-5".parse()?;
    /// assert!(stack.side_indices(&pages, SheetSide::Front)?.eq([1, 4]));
    /// assert!(stack.side_indices(&pages, SheetSide::Back)?.eq([3]));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn side_indices<'a>(
        &'a self,
        pages: &'a [Page],
        side: SheetSide,
    ) -> Result<impl Iterator<Item = usize> + 'a, PageSelectionError> {
        let recorded = self.has_recorded_sides(pages)?;
        Ok(self
            .indices(pages)?
            .enumerate()
            .filter_map(move |(position, index)| {
                side.matches(&pages[index], position, recorded)
                    .then_some(index)
            }))
    }

    /// Narrows this list to one side using [Self::side_indices].
    ///
    /// Returns `None` if no pages match, so an empty result never selects the document.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole selection.
    pub fn for_side(
        &self,
        pages: &[Page],
        side: SheetSide,
    ) -> Result<Option<Self>, PageSelectionError> {
        Ok(Self::from_indices(self.side_indices(pages, side)?).ok())
    }

    /// Lists zero-based positions of blank backs in a selection.
    ///
    /// [Self::side_indices] uses recorded sides or a front-first stack.
    /// The test uses [Page::source_is_blank] even when the visible crop is blank.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole selection.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Page, PageSelection};
    ///
    /// let white = image::GrayImage::from_pixel(12, 8, image::Luma([255]));
    /// let page = Page::from_image(white.into(), "Sheet".into())?;
    /// let pages = vec![page; 5];
    /// let selection: PageSelection = "2,4,5".parse()?;
    /// assert!(selection.blank_backs(&pages)?.eq([3]));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn blank_backs<'a>(
        &'a self,
        pages: &'a [Page],
    ) -> Result<impl Iterator<Item = usize> + 'a, PageSelectionError> {
        Ok(self
            .side_indices(pages, SheetSide::Back)?
            .filter(|&index| pages[index].source_is_blank()))
    }

    /// Turns selected backs through 180 degrees and returns the number of views changed.
    ///
    /// [Self::side_indices] follows the original sides after splitting, removal or movement.
    /// An unmarked selection starts with a front and alternates in document order.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole edit.
    pub fn rotate_backs(&self, pages: &mut [Page]) -> Result<usize, PageSelectionError> {
        let recorded = self.has_recorded_sides(pages)?;
        let mut count = 0;
        for (position, index) in self.indices(pages)?.enumerate() {
            if SheetSide::Back.matches(&pages[index], position, recorded) {
                pages[index].rotate_half_turn();
                count += 1;
            }
        }
        Ok(count)
    }

    /// Turns every second page of an explicitly paired selection in document order.
    ///
    /// Use this to override recorded sides for a stack that begins at a different front.
    /// The first selected page is a front. Recorded side labels remain unchanged.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole edit.
    pub fn rotate_paired_backs(&self, pages: &mut [Page]) -> Result<usize, PageSelectionError> {
        let mut count = 0;
        for index in self.indices(pages)?.skip(1).step_by(super::DUPLEX_SIDES) {
            pages[index].rotate_half_turn();
            count += 1;
        }
        Ok(count)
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
    fn page_positions_round_trip_and_reject_unrepresentable_numbers() {
        let choice = PageSelection::from_indices([8, 1, 8, 0, 2, 4, 10, 9]).unwrap();
        assert_eq!(choice.to_string(), "1-3, 5, 9-11");
        assert_eq!(choice.to_string().parse::<PageSelection>().unwrap(), choice);
        assert!(PageSelection::from_indices([]).is_err());
        assert!(PageSelection::from_indices([1, usize::MAX]).is_err());
        let edge = PageSelection::from_indices([usize::MAX - 1]).unwrap();
        assert_eq!(edge.to_string(), usize::MAX.to_string());
    }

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
