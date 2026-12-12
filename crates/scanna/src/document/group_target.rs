mod error;
use super::{Document, Page, PageSelection, PageSelectionError};
pub use error::GroupTargetChanged;

/// A group edit tied to the selected positions and their original page views.
///
/// The snapshots share image data with the document.
/// A change outside the target does not invalidate the edit.
///
/// # Examples
///
/// ```
/// use scanna::{Document, GroupTarget, Page};
///
/// let mut document = Document::default();
/// document.append(vec![Page::from_image(image::DynamicImage::new_luma8(8, 8), "Invoice".into())?]);
/// let selected = "1".parse()?;
/// let target = GroupTarget::capture(&document, &selected)?;
/// assert!(target.apply(&mut document, &selected, "March")?);
/// assert_eq!(document.groups(), ["March"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct GroupTarget {
    selection: PageSelection,
    views: Vec<Page>,
}

impl GroupTarget {
    /// Retains the selected views until the edit is applied or dismissed.
    ///
    /// # Errors
    ///
    /// Returns an error if any requested page is absent.
    pub fn capture(
        document: &Document,
        selection: &PageSelection,
    ) -> Result<Self, PageSelectionError> {
        let pages = document.pages();
        let views = selection
            .indices(pages)?
            .map(|i| pages[i].clone())
            .collect();
        Ok(Self {
            selection: selection.clone(),
            views,
        })
    }

    /// Returns the page numbers shown when the edit began.
    pub fn selection(&self) -> &PageSelection {
        &self.selection
    }

    /// Returns the number of distinct target pages.
    pub fn page_count(&self) -> usize {
        self.views.len()
    }

    /// Checks the live selection and each original view, including its group.
    pub fn matches(&self, document: &Document, current: &PageSelection) -> bool {
        let pages = document.pages();
        current == &self.selection
            && current.indices(pages).is_ok_and(|indices| {
                indices
                    .zip(&self.views)
                    .all(|(i, original)| pages[i].same_view(original))
            })
    }

    /// Returns whether assigning the trimmed name would change at least one group.
    pub fn would_change(&self, name: &str) -> bool {
        let name = super::GroupName::new(name).map(super::GroupName::as_str);
        self.views.iter().any(|page| page.group() != name)
    }

    /// Assigns the trimmed name to every target and reports whether anything changed.
    ///
    /// An empty name removes the group.
    ///
    /// # Errors
    ///
    /// Rejects the entire edit if the selection or any target view changed.
    pub fn apply(
        &self,
        document: &mut Document,
        current: &PageSelection,
        name: &str,
    ) -> Result<bool, GroupTargetChanged> {
        if !self.matches(document, current) {
            return Err(GroupTargetChanged);
        }
        if !self.would_change(name) {
            return Ok(false);
        }
        let indices: Vec<_> = current
            .indices(document.pages())
            .map_err(|_| GroupTargetChanged)?
            .collect();
        document.assign_group(&indices, name);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    fn document() -> Document {
        let mut document = Document::default();
        for title in ["One", "Two", "Three"] {
            document.append(vec![
                Page::from_image(DynamicImage::new_luma8(8, 16), title.into()).unwrap(),
            ]);
        }
        document
    }

    #[test]
    fn changing_the_selection_or_replacing_a_view_rejects_the_whole_edit() {
        let mut document = document();
        let pages = "1, 3".parse().unwrap();
        let target = GroupTarget::capture(&document, &pages).unwrap();
        assert_eq!(target.page_count(), 2);
        let different = "2-3".parse().unwrap();
        assert_eq!(
            target.apply(&mut document, &different, "Book"),
            Err(GroupTargetChanged)
        );
        document.rotate(true);
        assert_eq!(
            target.apply(&mut document, &pages, "Book"),
            Err(GroupTargetChanged)
        );
        document.rotate(false);
        assert!(target.matches(&document, &pages));
        document.reorder(0, 1);
        assert!(!target.matches(&document, &pages));
        document.reorder(1, 0);
        document.remove();
        assert_eq!(
            target.apply(&mut document, &pages, "Book"),
            Err(GroupTargetChanged)
        );
        assert!(document.groups().is_empty());
    }

    #[test]
    fn another_writer_cannot_lose_a_group_or_block_unrelated_pages() {
        let mut document = document();
        let pages = "3, 1, 1".parse().unwrap();
        let target = GroupTarget::capture(&document, &pages).unwrap();
        document.assign_group(&[1], "Other");
        assert_eq!(target.apply(&mut document, &pages, " Book "), Ok(true));
        assert_eq!(document.groups(), ["Book", "Other"]);
        assert_eq!(
            target.apply(&mut document, &pages, "Old"),
            Err(GroupTargetChanged)
        );
        let target = GroupTarget::capture(&document, &pages).unwrap();
        assert_eq!(target.apply(&mut document, &pages, "Book"), Ok(false));
        assert_eq!(target.apply(&mut document, &pages, " "), Ok(true));
        assert_eq!(document.groups(), ["Other"]);
    }

    #[test]
    fn different_regions_of_the_same_image_are_distinct_targets() {
        let mut document = document();
        let original = document.pages()[0].clone();
        let regions = original
            .regions(&[[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]])
            .unwrap();
        document.replace(0, regions[0].clone());
        let pages = "1".parse().unwrap();
        let target = GroupTarget::capture(&document, &pages).unwrap();
        document.replace(0, regions[1].clone());
        assert_eq!(
            target.apply(&mut document, &pages, "Left"),
            Err(GroupTargetChanged)
        );
        assert!(document.groups().is_empty());
    }
}
