use super::{Page, PageNumber, PageSelection, PageSelectionError};

/// Destination of a selection in the original document order.
///
/// A step preserves each selected run at the edge.
/// A drop gathers all selected pages in order beside the specified page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PageMove {
    /// Shift each movable run one page toward the start.
    Earlier,
    /// Shift each movable run one page toward the end.
    Later,
    /// Place the selection immediately before this unselected page.
    Before(PageNumber),
    /// Place the selection immediately after this unselected page.
    After(PageNumber),
}

impl PageSelection {
    /// Returns the page positions a move would select without editing the document.
    ///
    /// The original selection is returned for a drop on a selected page or a step at the edge.
    ///
    /// # Errors
    ///
    /// Returns an error if the document is empty or a position is outside it.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Page, PageMove, PageSelection};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Sheet".into())?;
    /// let pages = vec![page; 3];
    /// let choice: PageSelection = "1, 3".parse()?;
    /// let target = PageMove::After("2".parse()?);
    /// assert_eq!(choice.preview_move(&pages, target)?, "2-3".parse()?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn preview_move(
        &self,
        pages: &[Page],
        movement: PageMove,
    ) -> Result<Self, PageSelectionError> {
        let count = pages.len();
        self.validate_count(count)?;
        match movement {
            PageMove::Earlier | PageMove::Later => {
                let spans = self.0.iter().map(|span| match movement {
                    PageMove::Earlier if span.start > 0 => span.start - 1..span.end - 1,
                    PageMove::Later if span.end < count => span.start + 1..span.end + 1,
                    _ => span.clone(),
                });
                Ok(Self::merge(spans.collect()))
            }
            PageMove::Before(number) | PageMove::After(number) => {
                let anchor = number.index();
                if anchor >= count {
                    return Err(PageSelectionError::OutOfBounds { count });
                }
                let mut start = anchor + usize::from(matches!(movement, PageMove::After(_)));
                let mut size = 0;
                for span in &self.0 {
                    if span.contains(&anchor) {
                        return Ok(self.clone());
                    }
                    if span.end <= anchor {
                        start -= span.len();
                    }
                    size += span.len();
                }
                Ok(Self(std::iter::once(start..start + size).collect()))
            }
        }
    }

    /// Checks whether a move would change the current order.
    ///
    /// An invalid selection, missing anchor or drop onto a marked page returns false.
    pub fn can_move(&self, pages: &[Page], movement: PageMove) -> bool {
        self.preview_move(pages, movement)
            .is_ok_and(|next| next != *self)
    }

    /// Moves pages in place and returns their new selection, or `None` if unchanged.
    ///
    /// Both selected and remaining pages keep their relative order.
    /// Dropping on a selected page has no effect.
    ///
    /// # Errors
    ///
    /// Invalid positions leave the full slice unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Page, PageMove, PageSelection};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Sheet".into())?;
    /// let mut pages = vec![page; 4];
    /// let selected: PageSelection = "1, 3".parse()?;
    /// let moved = selected.reorder(&mut pages, PageMove::Earlier)?;
    /// assert_eq!(moved, Some("1-2".parse()?));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn reorder(
        &self,
        pages: &mut [Page],
        movement: PageMove,
    ) -> Result<Option<Self>, PageSelectionError> {
        self.apply_move(pages, movement, None)
    }

    fn membership(&self, count: usize) -> impl Iterator<Item = bool> {
        let mut positions = self.0.iter().cloned().flatten().peekable();
        (0..count).map(move |index| positions.next_if_eq(&index).is_some())
    }

    pub(in crate::document) fn apply_move(
        &self,
        pages: &mut [Page],
        movement: PageMove,
        focus: Option<&mut usize>,
    ) -> Result<Option<Self>, PageSelectionError> {
        let next = self.preview_move(pages, movement)?;
        if next == *self {
            return Ok(None);
        }
        // Each old position maps to the next free slot of the same kind.
        let mut targets = {
            let mut selected = next.0.iter().cloned().flatten();
            let mut others = next
                .membership(pages.len())
                .enumerate()
                .filter_map(|(index, marked)| (!marked).then_some(index));
            self.membership(pages.len())
                .map(|marked| {
                    if marked {
                        selected.next()
                    } else {
                        others.next()
                    }
                    .expect("a move preserves both partition sizes")
                })
                .collect::<Vec<_>>()
        };
        if let Some(position) = focus {
            *position = targets[*position];
        }
        // Carry the destination through each swap so a page reaches its slot only once.
        for index in 0..pages.len() {
            while targets[index] != index {
                let to = targets[index];
                pages.swap(index, to);
                targets.swap(index, to);
            }
        }
        Ok(Some(next))
    }
}
