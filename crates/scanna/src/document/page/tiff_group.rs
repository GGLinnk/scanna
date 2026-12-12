//! Carry an explicitly shared group in the ASCII description of a TIFF image.

use super::Page;
use std::io::{Read, Seek};
use tiff::{
    decoder::{Decoder, Limits},
    tags::{Tag, Type},
};
use url::form_urlencoded;

const FIELD: &str = "ScannaGroup";
const NUL_BYTES: usize = 1;

fn description(name: &str) -> String {
    form_urlencoded::Serializer::new(String::new())
        .append_pair(FIELD, name)
        .finish()
}

impl Page {
    /// Chooses whether TIFF writers may include this page's current group name.
    ///
    /// Apply this to export copies after grouping and cleanup.
    /// The choice covers numbered areas and lasts until the group changes.
    /// Newly imported pages always start with sharing disabled.
    /// Anyone with the TIFF can read an included name.
    pub fn include_group_in_tiff(&mut self, include: bool) {
        self.share_group = include && self.group.is_some();
        let share = self.share_group;
        for view in self.area_views_mut() {
            view.share_group = share;
        }
    }

    /// Returns the group name to include in a TIFF export, if permitted.
    pub fn tiff_group(&self) -> Option<&str> {
        self.group().filter(|_| self.share_group)
    }

    pub(in crate::document) fn tiff_description(&self) -> tiff::TiffResult<Option<String>> {
        let Some(name) = self.tiff_group() else {
            return Ok(None);
        };
        let limit = Limits::default().ifd_value_size;
        if name.len() >= limit {
            return Err(tiff::TiffError::LimitsExceeded);
        }
        let value = description(name);
        if value.len() + NUL_BYTES > limit {
            return Err(tiff::TiffError::LimitsExceeded);
        }
        Ok(Some(value))
    }

    pub(in crate::document) fn read_tiff_group(
        decoder: &mut Decoder<impl Read + Seek>,
    ) -> Option<String> {
        let tag = Tag::ImageDescription;
        let entry = decoder.image_ifd().find_entry(tag)?;
        let count = usize::try_from(entry.count()).ok()?;
        if entry.field_type() != Type::ASCII || count > Limits::default().ifd_value_size {
            return None;
        }
        let value = decoder.get_tag_ascii_string(tag).ok()?;
        if value.len() + NUL_BYTES != count || !value.starts_with(FIELD) {
            return None;
        }
        let (key, name) = form_urlencoded::parse(value.as_bytes()).next()?;
        // A single canonical field excludes other descriptions and malformed UTF-8.
        if key != FIELD || name.is_empty() || name.trim() != name || description(&name) != value {
            return None;
        }
        Some(name.into_owned())
    }
}
