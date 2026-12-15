//! Inspect received physical sides without changing the order of the acquisition.

use crate::{Page, PageNumber};

/// Read-only snapshots of one transfer, in delivery order.
///
/// Extend the review with the completed sides received from [super::ScanPreview::on_page]
/// or [super::acquire_with_pages]. Keep it on the consuming thread.
/// A selected side stays selected even as new sides arrive. The live view has no selection.
/// Snapshots remain available until the review or its returned pages are dropped.
#[derive(Default)]
pub struct ScanReview {
    sides: Vec<Page>,
    selection: Option<PageNumber>,
}

impl Extend<Page> for ScanReview {
    fn extend<T: IntoIterator<Item = Page>>(&mut self, sides: T) {
        self.sides.extend(sides);
    }
}

impl ScanReview {
    /// Returns every completed side, including backs before blank filtering and pages before splitting.
    pub fn sides(&self) -> &[Page] {
        &self.sides
    }

    /// Returns the number of the side held on screen, or `None` while following the scanner.
    pub fn selection(&self) -> Option<PageNumber> {
        self.selection
    }

    /// Holds a received side by its one-based number or returns to the live view with `None`.
    ///
    /// Returns `false` and leaves the view untouched if that side has not arrived.
    pub fn select(&mut self, side: Option<PageNumber>) -> bool {
        if side.is_some_and(|number| number.index() >= self.sides.len()) {
            return false;
        }
        self.selection = side;
        true
    }

    /// Returns the selected side or the latest completed side in the live view.
    pub fn position(&self) -> Option<PageNumber> {
        self.selection.or_else(|| {
            self.sides
                .len()
                .checked_sub(1)
                .and_then(PageNumber::from_index)
        })
    }

    /// Recovers every snapshot in delivery order, regardless of which side was selected.
    pub fn into_sides(self) -> Vec<Page> {
        self.sides
    }
}
