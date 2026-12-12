//! Keep duplex identity in the page name without storing paths or scanner identifiers.

use super::{
    Page, SheetSide,
    defaults::{PAGE_NAME, TIFF_SIDES},
};
use std::io::{Read, Seek};
use tiff::{decoder::Decoder, tags::Type};

impl Page {
    pub(in crate::document) fn tiff_side_name(&self) -> Option<&'static str> {
        let side = self.sheet_side()?;
        TIFF_SIDES.iter().find_map(|&(recorded, blank, name)| {
            (recorded == side && blank == self.source_is_blank()).then_some(name)
        })
    }

    pub(in crate::document) fn tiff_side(
        decoder: &mut Decoder<impl Read + Seek>,
    ) -> Option<(SheetSide, bool)> {
        let entry = decoder.image_ifd().find_entry(PAGE_NAME)?;
        // Read only exact candidate lengths, including the terminating NUL.
        if entry.field_type() != Type::ASCII
            || !TIFF_SIDES
                .iter()
                .any(|(_, _, name)| entry.count() == name.len() as u64 + 1)
        {
            return None;
        }
        let value = decoder.get_tag_ascii_string(PAGE_NAME).ok()?;
        TIFF_SIDES.iter().find_map(|&(side, blank, name)| {
            (value == name && entry.count() == name.len() as u64 + 1).then_some((side, blank))
        })
    }

    pub(in crate::document) fn restore_tiff_side(&mut self, recorded: Option<(SheetSide, bool)>) {
        if let Some((side, originally_blank)) = recorded {
            self.side = Some(side);
            // A label alone cannot authorize dropping printed pixels.
            self.blank_source &= originally_blank;
        }
    }
}
