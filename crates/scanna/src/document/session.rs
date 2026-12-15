use super::{
    GroupAssignment, GroupAssignmentError, Page, PageMove, PageNumber, PageOrientation,
    PageRotation, PageSelection, PageSelectionError, PageTurn,
};

/// Ordered pages with an optional focused page.
#[derive(Default, Clone)]
pub struct Document {
    pages: Vec<Page>,
    selected: Option<usize>,
}

impl Document {
    /// Lists editable source pages in document order.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// Lists every output view in source order, then in numbered area order.
    ///
    /// Editing and page selections still address the entries of [Self::pages].
    pub fn output_views(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter().flat_map(Page::output_views)
    }

    /// Returns the selected page index, when the document contains pages.
    pub fn selection(&self) -> Option<usize> {
        self.selected
    }

    /// Returns the selected page.
    pub fn page(&self) -> Option<&Page> {
        self.pages.get(self.selected?)
    }

    /// Returns the selected page for editing.
    pub fn page_mut(&mut self) -> Option<&mut Page> {
        self.pages.get_mut(self.selected?)
    }

    /// Selects an existing page.
    pub fn select(&mut self, index: usize) {
        if index < self.pages.len() {
            self.selected = Some(index);
        }
    }

    /// Appends pages and selects the first new page.
    pub fn append(&mut self, pages: Vec<Page>) {
        if !pages.is_empty() {
            self.selected = Some(self.pages.len());
            self.pages.extend(pages);
        }
    }

    /// Returns pages in document order, restricted to one named group when supplied.
    pub fn collect_pages(&self, group: Option<&str>) -> Vec<Page> {
        self.pages
            .iter()
            .filter(|page| group.is_none_or(|name| page.group() == Some(name)))
            .cloned()
            .collect()
    }

    /// Lists group names in order of first appearance.
    pub fn groups(&self) -> Vec<&str> {
        self.group_counts()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    /// Lists named groups and their page counts in order of first appearance.
    ///
    /// Ungrouped pages do not appear in the result.
    /// Use [`PageSelection::for_group`] to locate a group's pages.
    pub fn group_counts(&self) -> Vec<(&str, usize)> {
        let mut positions = std::collections::HashMap::new();
        let mut groups = Vec::new();
        for name in self.pages.iter().filter_map(Page::group) {
            let index = positions.entry(name).or_insert_with(|| {
                groups.push((name, 0));
                groups.len() - 1
            });
            groups[*index].1 += 1;
        }
        groups
    }

    /// Assigns existing pages to a group independently of the visible selection.
    pub fn assign_group(&mut self, indices: &[usize], name: &str) {
        for &index in indices {
            if let Some(page) = self.pages.get_mut(index) {
                page.set_group(name);
            }
        }
    }

    /// Applies [group assignments](GroupAssignment::apply) without changing the focused page.
    ///
    /// Returns the number of pages whose group changed.
    ///
    /// # Errors
    ///
    /// Invalid or conflicting selections and missing or ungrouped references leave the document intact.
    pub fn assign_groups<'s, 'a>(
        &mut self,
        assignments: impl IntoIterator<Item = (&'s PageSelection, GroupAssignment<'a>)>,
    ) -> Result<usize, GroupAssignmentError> {
        GroupAssignment::apply(&mut self.pages, assignments)
    }

    /// Inserts pages before the given position and focuses the first insertion.
    pub fn insert(&mut self, index: usize, pages: Vec<Page>) {
        if !pages.is_empty() {
            let at = index.min(self.pages.len());
            self.pages.splice(at..at, pages);
            self.selected = Some(at);
        }
    }

    /// Moves a page to its final index while preserving every other page's relative order.
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.pages.len() && to < self.pages.len() && from != to {
            let page = self.pages.remove(from);
            self.pages.insert(to, page);
            self.select(to);
        }
    }

    /// Moves a selection as one edit and keeps the same page in focus.
    ///
    /// Returns the new selection or `None` for an unchanged order.
    ///
    /// # Errors
    ///
    /// A missing page or destination leaves the order and focus unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Document, Page, PageMove, PageNumber};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Sheet".into())?;
    /// let mut document = Document::default();
    /// document.append(vec![page; 4]);
    /// let last = PageNumber::new(4).unwrap();
    /// let moved = document.move_pages(&"1, 3".parse()?, PageMove::After(last))?;
    /// assert_eq!(moved, Some("3-4".parse()?));
    /// assert_eq!(document.selection(), Some(2));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn move_pages(
        &mut self,
        selection: &PageSelection,
        movement: PageMove,
    ) -> Result<Option<PageSelection>, PageSelectionError> {
        selection.apply_move(&mut self.pages, movement, self.selected.as_mut())
    }

    /// Replaces a successful edit in place and keeps the current selection.
    pub fn replace(&mut self, index: usize, page: Page) {
        if let Some(slot) = self.pages.get_mut(index) {
            *slot = page;
        }
    }

    /// Replaces one source with its processed views in a single edit.
    ///
    /// An empty list removes the source.
    /// Focus follows the same source or the first replacement when the focus was processed.
    /// A missing source leaves the document unchanged.
    pub fn replace_pages(&mut self, number: PageNumber, pages: Vec<Page>) {
        let index = number.index();
        if index >= self.pages.len() {
            return;
        }
        let count = pages.len();
        self.pages.splice(index..=index, pages);
        self.selected = self.selected.and_then(|selected| {
            let next = if index < selected {
                selected - 1 + count
            } else {
                selected
            };
            self.pages.len().checked_sub(1).map(|last| next.min(last))
        });
    }

    /// Rotates the selected page in place.
    pub fn rotate(&mut self, clockwise: bool) {
        if let Some(index) = self.selected {
            self.pages[index].rotate(clockwise);
        }
    }

    /// Turns the chosen pages without moving the focused page or changing the order.
    ///
    /// [PageSelection::rotate_pages] counts each selected source once.
    ///
    /// # Errors
    ///
    /// An empty document or a missing selected page rejects the whole edit.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Document, Page, PageTurn};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 6), "Original".into())?;
    /// let mut document = Document::default();
    /// document.append(vec![page; 4]);
    /// document.select(2);
    /// assert_eq!(document.rotate_pages(&"2,4".parse()?, PageTurn::Right)?, 2);
    /// assert_eq!(document.pages()[1].dimensions(), [6, 8]);
    /// assert_eq!(document.page().unwrap().dimensions(), [8, 6]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn rotate_pages(
        &mut self,
        selection: &PageSelection,
        turn: PageTurn,
    ) -> Result<usize, PageSelectionError> {
        selection.rotate_pages(&mut self.pages, turn)
    }

    /// Sets the physical orientation of selected pages and preserves the current focus.
    ///
    /// Only mismatched sources turn, including all their numbered areas.
    /// The result counts changed sources.
    ///
    /// # Errors
    ///
    /// An empty document or a missing selected page leaves the document unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Document, Page, PageOrientation};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 6), "Original".into())?;
    /// let mut document = Document::default();
    /// document.append(vec![page; 2]);
    /// let both = "1-2".parse()?;
    /// assert_eq!(document.orient_pages(&both, PageOrientation::Portrait)?, 2);
    /// assert_eq!(document.orient_pages(&both, PageOrientation::Portrait)?, 0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn orient_pages(
        &mut self,
        selection: &PageSelection,
        target: PageOrientation,
    ) -> Result<usize, PageSelectionError> {
        selection.apply_rotation(&mut self.pages, PageRotation::Orient(target))
    }

    /// Records a front-first pairing for the given pages without changing focus.
    ///
    /// [PageSelection::record_sides] leaves the stack alone if any side is already known.
    ///
    /// # Errors
    ///
    /// An empty document or a missing selected page rejects the whole edit.
    pub fn record_sides(&mut self, selection: &PageSelection) -> Result<bool, PageSelectionError> {
        selection.record_sides(&mut self.pages)
    }

    /// Turns selected backs through 180 degrees and returns the number of views changed.
    ///
    /// [PageSelection::side_indices] uses recorded sides where available.
    /// An unmarked stack starts with the first selected page as a front.
    /// Unselected pages and the current focus stay unchanged.
    ///
    /// # Errors
    ///
    /// An empty document or a missing selected page rejects the whole edit.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{Document, Page};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 6), "Sheet".into())?;
    /// let mut document = Document::default();
    /// document.append(vec![page.clone(); 5]);
    /// assert_eq!(document.rotate_backs(&"2,4,5".parse()?)?, 1);
    /// assert!(!document.pages()[3].same_view(&page));
    /// assert!(document.pages()[4].same_view(&page));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn rotate_backs(&mut self, selection: &PageSelection) -> Result<usize, PageSelectionError> {
        selection.rotate_backs(&mut self.pages)
    }

    /// Moves the selected page one position while retaining the selection.
    pub fn move_page(&mut self, offset: isize) {
        if let Some(index) = self.selected
            && let Some(destination) = index.checked_add_signed(offset)
            && destination < self.pages.len()
        {
            self.reorder(index, destination);
        }
    }

    /// Returns the removed page and its original position for undo.
    pub fn remove(&mut self) -> Option<(usize, Page)> {
        let index = self.selected?;
        let page = self.pages.remove(index);
        self.selected = self.pages.len().checked_sub(1).map(|last| index.min(last));
        Some((index, page))
    }

    /// Inserts a removed page back at its original position, if available.
    pub fn restore(&mut self, index: usize, page: Page) {
        let index = index.min(self.pages.len());
        self.pages.insert(index, page);
        self.selected = Some(index);
    }
}
