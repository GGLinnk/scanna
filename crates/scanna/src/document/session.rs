use super::Page;

#[derive(Default)]
pub struct Document {
    pages: Vec<Page>,
    selected: Option<usize>,
}

impl Document {
    /// Lists pages in export order.
    pub fn pages(&self) -> &[Page] {
        &self.pages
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

    /// Rotates the selected page in place.
    pub fn rotate(&mut self, clockwise: bool) {
        if let Some(index) = self.selected {
            self.pages[index].rotate(clockwise);
        }
    }

    /// Moves the selected page one position while retaining the selection.
    pub fn move_page(&mut self, offset: isize) {
        if let Some(index) = self.selected
            && let Some(destination) = index.checked_add_signed(offset)
            && destination < self.pages.len()
        {
            self.pages.swap(index, destination);
            self.selected = Some(destination);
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
