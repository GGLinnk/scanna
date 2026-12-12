use crate::{AreaIndex, Page, PageNumber};

/// One output view in a print job, with its position in the source document.
#[derive(Clone, Copy)]
pub struct PrintPage<'a> {
    /// One-based page number before selecting and expanding numbered areas.
    pub source: PageNumber,
    /// Zero-based area on that source, absent for an ordinary page.
    pub area: Option<AreaIndex>,
    /// The exact crop and orientation sent to the printer.
    pub page: &'a Page,
}
