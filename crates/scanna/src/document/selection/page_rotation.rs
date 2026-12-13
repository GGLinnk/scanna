//! Apply a relative turn or a target orientation to the original page selection.

use super::{PageSelection, PageSelectionError, PageTurn};
use crate::{Page, PageOrientation};

/// A manual page adjustment, independent of the printer orientation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageRotation {
    /// Keep the current view.
    #[default]
    Keep,
    /// Turn every selected page by the same angle.
    Turn(PageTurn),
    /// Turn only pages whose orientation differs from the target.
    Orient(PageOrientation),
}

impl PageRotation {
    /// Adjusts one source and all of its numbered areas.
    ///
    /// Returns whether the page changed.
    pub fn apply(self, page: &mut Page) -> bool {
        match self {
            Self::Keep => false,
            Self::Turn(turn) => {
                turn.apply(page);
                true
            }
            Self::Orient(target) => page.set_orientation(target),
        }
    }
}

impl PageSelection {
    /// Applies a manual setting once per selected source and counts the changed sources.
    ///
    /// Manual changes take precedence over automatic text orientation.
    /// Matching pages and squares stay untouched when choosing a target orientation.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page rejects the whole edit.
    pub fn apply_rotation(
        &self,
        pages: &mut [Page],
        rotation: PageRotation,
    ) -> Result<usize, PageSelectionError> {
        let mut count = 0;
        for index in self.indices(pages)? {
            if rotation.apply(&mut pages[index]) {
                count += 1;
            }
        }
        Ok(count)
    }
}
