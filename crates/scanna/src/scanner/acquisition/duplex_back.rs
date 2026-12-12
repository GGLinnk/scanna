use crate::{Page, SheetSide};

/// Orientation of the back of each sheet in a front-first duplex stack.
///
/// Correction precedes page framing, recognition and blank removal.
/// The physical order of the sides stays unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DuplexBack {
    /// Keep the orientation supplied by the device.
    #[default]
    AsScanned,
    /// Turn each back upside down for sheets bound along the opposite edge.
    Rotate180,
}

impl DuplexBack {
    /// Applies this choice to recorded backs, including repeated views.
    ///
    /// Only when the entire stack lacks recorded sides, alternate from a front.
    /// In that case, apply the turn before filtering or moving pages.
    /// A scan acquired with this correction already includes the turn.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{DuplexBack, Page};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 6), "Sheet".into())?;
    /// let mut pages = [page.clone(), page.clone(), page.clone()];
    /// DuplexBack::Rotate180.apply(&mut pages);
    /// assert!(pages[0].same_view(&page));
    /// assert!(!pages[1].same_view(&page));
    /// assert!(pages[2].same_view(&page));
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn apply(self, pages: &mut [Page]) {
        let recorded = pages.iter().any(|page| page.sheet_side().is_some());
        for (position, page) in pages.iter_mut().enumerate() {
            if SheetSide::Back.matches(page, position, recorded) {
                self.turn(page);
            }
        }
    }

    pub(super) fn turn(self, back: &mut Page) {
        match self {
            Self::AsScanned => {}
            Self::Rotate180 => back.rotate_half_turn(),
        }
    }
}
