use crate::Page;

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
    /// Applies this choice to an ordered batch of alternating fronts and backs.
    ///
    /// The first page is a front. An unmatched last front stays unchanged.
    /// Call this before selecting, regrouping or dropping blank sides.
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
        for [_, back] in pages.as_chunks_mut::<2>().0 {
            self.turn(back);
        }
    }

    pub(super) fn turn(self, back: &mut Page) {
        match self {
            Self::AsScanned => {}
            Self::Rotate180 => {
                back.rotate(true);
                back.rotate(true);
            }
        }
    }
}
