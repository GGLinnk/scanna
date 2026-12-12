//! Numbered output views share the source pixels and never contain nested frames.

use super::{DocumentError, Page};
use std::{borrow::Cow, sync::Arc};

/// Zero-based position of a numbered area on one source page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaIndex(pub usize);

#[derive(Clone)]
pub(super) struct Areas {
    bounds: Vec<[f32; 4]>,
    selected: AreaIndex,
    views: Vec<Page>,
}

impl Page {
    /// Returns the ordered edges on the oriented full page and the active area.
    ///
    /// An empty slice has no active area and uses the default index.
    pub fn areas(&self) -> (&[[f32; 4]], AreaIndex) {
        self.areas.as_ref().map_or_else(Default::default, |areas| {
            (areas.bounds.as_slice(), areas.selected)
        })
    }

    /// Sets the numbered output areas without splitting the source page.
    ///
    /// Each rectangle uses normalized left, top, right and bottom edges.
    /// An empty slice restores the underlying single crop.
    /// Changing areas on a clone leaves the original unchanged.
    ///
    /// # Errors
    ///
    /// Invalid edges or a missing active area reject the edit and preserve all previous views.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{AreaIndex, Page};
    ///
    /// let mut page = Page::from_image(image::DynamicImage::new_luma8(9, 6), "Book".into())?;
    /// page.set_areas(&Page::BOOK_SPREAD, AreaIndex(1))?;
    /// assert_eq!(page.output_views()[0].dimensions(), [5, 6]);
    /// assert_eq!(page.active_view().dimensions(), [4, 6]);
    /// page.rotate(true);
    /// assert_eq!(page.active_view().dimensions(), [6, 4]);
    /// page.set_areas(&[], AreaIndex::default())?;
    /// assert_eq!(page.output_views()[0].dimensions(), [6, 9]);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn set_areas(
        &mut self,
        bounds: &[[f32; 4]],
        selected: AreaIndex,
    ) -> Result<(), DocumentError> {
        if selected.0 >= bounds.len().max(1) {
            return Err(DocumentError::InvalidPreviewRegion);
        }
        if bounds.is_empty() {
            self.areas = None;
        } else if self.areas().0 == bounds {
            self.select_area(selected);
        } else {
            let mut views = self.regions(bounds)?;
            self.keep_corrections(&mut views);
            self.areas = Some(Arc::new(Areas {
                bounds: bounds.to_vec(),
                selected,
                views,
            }));
        }
        Ok(())
    }

    /// Moves editing focus to an existing area without changing the output order.
    pub fn select_area(&mut self, selected: AreaIndex) {
        if let Some(areas) = &mut self.areas
            && selected.0 < areas.views.len()
            && areas.selected != selected
        {
            Arc::make_mut(areas).selected = selected;
        }
    }

    /// Returns the independent crops for export in numbered order.
    ///
    /// A page without numbered areas returns itself as the only view.
    /// Document selection, movement and undo continue to address the source page.
    pub fn output_views(&self) -> &[Self] {
        self.areas.as_ref().map_or_else(
            || std::slice::from_ref(self),
            |areas| areas.views.as_slice(),
        )
    }

    /// Returns the active area for single-image operations, or the ordinary page crop.
    pub fn active_view(&self) -> &Self {
        self.areas
            .as_ref()
            .map_or(self, |areas| &areas.views[areas.selected.0])
    }

    pub(crate) fn for_output(pages: &[Self]) -> Cow<'_, [Self]> {
        if pages.iter().any(|page| page.areas.is_some()) {
            Cow::Owned(pages.iter().flat_map(Self::output_views).cloned().collect())
        } else {
            Cow::Borrowed(pages)
        }
    }

    pub(crate) fn set_series(&mut self, identity: &Arc<()>) {
        self.series = Some(Arc::clone(identity));
        for view in self.area_views_mut() {
            view.series = Some(Arc::clone(identity));
        }
    }

    pub(super) fn area_views_mut(&mut self) -> &mut [Self] {
        match &mut self.areas {
            Some(areas) => &mut Arc::make_mut(areas).views,
            None => &mut [],
        }
    }

    pub(super) fn rotate_areas(&mut self, clockwise: bool) {
        if let Some(areas) = &mut self.areas {
            let areas = Arc::make_mut(areas);
            for (bounds, view) in areas.bounds.iter_mut().zip(&mut areas.views) {
                view.rotate(clockwise);
                *bounds = view.crop();
            }
        }
    }

    pub(super) fn same_areas(&self, other: &Self) -> bool {
        match (&self.areas, &other.areas) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                Arc::ptr_eq(a, b)
                    || a.views.len() == b.views.len()
                        && a.views
                            .iter()
                            .zip(&b.views)
                            .all(|(left, right)| left.same_view(right))
            }
            _ => false,
        }
    }
}
