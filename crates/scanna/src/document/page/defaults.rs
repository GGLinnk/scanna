use super::Page;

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
