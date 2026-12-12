use super::Page;

/// TIFF 6.0 [PageName](https://www.loc.gov/preservation/digital/formats/content/tiff_tags.shtml) is an ASCII field in each image directory.
pub(in crate::document) const PAGE_NAME: tiff::tags::Tag = tiff::tags::Tag::Unknown(285);
pub(super) const TIFF_SIDES: [(super::SheetSide, bool, &str); 4] = [
    (super::SheetSide::Front, false, "Scanna duplex front"),
    (super::SheetSide::Back, false, "Scanna duplex back"),
    (super::SheetSide::Front, true, "Scanna duplex blank front"),
    (super::SheetSide::Back, true, "Scanna duplex blank back"),
];
pub(super) const PREVIEW_EDGE: u32 = 960;
pub(super) const THUMBNAIL_EDGE: u32 = 72;
pub(super) const MAX_QUARTER_TURNS: u8 = 4;

impl Page {
    /// Left and right halves of the displayed page in reading order.
    ///
    /// Pass these to [Self::regions] before rotating an open book.
    /// On an odd width the center pixel column belongs to the left page.
    pub const BOOK_SPREAD: [[f32; 4]; 2] = [[0., 0., 0.5, 1.], [0.5, 0., 1., 1.]];
}
