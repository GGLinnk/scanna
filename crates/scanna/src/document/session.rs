use super::Page;

/// Ordered pages with an optional focused page.
#[derive(Default, Clone)]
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
        let mut names = Vec::new();
        for name in self.pages.iter().filter_map(Page::group) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// Assigns existing pages to a group independently of the visible selection.
    pub fn assign_group(&mut self, indices: &[usize], name: &str) {
        for &index in indices {
            if let Some(page) = self.pages.get_mut(index) {
                page.set_group(name);
            }
        }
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

    /// Replaces a successful edit in place and keeps the current selection.
    pub fn replace(&mut self, index: usize, page: Page) {
        if let Some(slot) = self.pages.get_mut(index) {
            *slot = page;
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
