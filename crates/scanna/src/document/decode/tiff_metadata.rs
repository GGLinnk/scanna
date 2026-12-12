//! Optional Scanna page metadata, read independently for each TIFF directory.

use crate::document::{Page, SheetSide};
use std::io::{Read, Seek};
use tiff::decoder::Decoder;

#[derive(Default)]
pub(super) struct TiffMetadata {
    side: Option<(SheetSide, bool)>,
    group: Option<String>,
}

impl TiffMetadata {
    pub(super) fn read(decoder: &mut Decoder<impl Read + Seek>) -> Self {
        Self {
            side: Page::tiff_side(decoder),
            group: Page::read_tiff_group(decoder),
        }
    }

    pub(super) fn apply(self, page: &mut Page) {
        page.restore_tiff_side(self.side);
        if let Some(name) = self.group {
            page.set_group(&name);
        }
    }
}
