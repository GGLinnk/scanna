/// The side of a sheet reported by a front-first duplex acquisition.
///
/// Several views cut from the same side retain the same value.
/// Removing or moving a view does not change the side of another page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetSide {
    /// The first face delivered for the sheet.
    Front,
    /// The reverse face delivered for the sheet.
    Back,
}

impl SheetSide {
    pub(crate) fn matches(self, page: &super::Page, index: usize, recorded: bool) -> bool {
        if recorded {
            page.sheet_side() == Some(self)
        } else {
            Self::at(index) == self
        }
    }

    pub(crate) fn at(index: usize) -> Self {
        if index.is_multiple_of(crate::document::DUPLEX_SIDES) {
            Self::Front
        } else {
            Self::Back
        }
    }
}
