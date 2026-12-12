use tiff::tags::{ResolutionUnit, Tag, Type};

use super::density;

const IFD_ENTRY_BYTES: usize = 12;

/// Reads the primary EXIF directory, whose resolution tags describe the full image.
pub(super) fn dpi(bytes: &[u8]) -> Option<[f32; 2]> {
    let little = match bytes.get(..4)? {
        b"II\x2a\x00" => true,
        b"MM\x00\x2a" => false,
        _ => return None,
    };
    let short = |data: &[u8]| {
        let pair = data.first_chunk::<2>().copied()?;
        Some(if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    };
    let long = |data: &[u8]| {
        let word = data.first_chunk::<4>().copied()?;
        Some(if little {
            u32::from_le_bytes(word)
        } else {
            u32::from_be_bytes(word)
        })
    };
    let directory = bytes.get(usize::try_from(long(bytes.get(4..)?)?).ok()?..)?;
    let count = usize::from(short(directory)?);
    let entries = directory.get(2..)?.get(..count * IFD_ENTRY_BYTES)?;
    let mut unit = ResolutionUnit::Inch.to_u16();
    let mut axes = [None; 2];
    for entry in entries.as_chunks::<IFD_ENTRY_BYTES>().0 {
        let tag = Tag::from_u16_exhaustive(short(entry)?);
        let kind = Type::from_u16(short(&entry[2..])?);
        if long(&entry[4..])? != 1 {
            continue;
        }
        let value = &entry[8..];
        match (tag, kind) {
            (Tag::ResolutionUnit, Some(Type::SHORT)) => unit = short(value)?,
            (Tag::XResolution | Tag::YResolution, Some(Type::RATIONAL)) => {
                let offset = usize::try_from(long(value)?).ok()?;
                let pair = bytes.get(offset..)?.get(..8)?;
                let numerator = long(pair)?;
                let denominator = long(&pair[4..])?;
                if numerator == 0 || denominator == 0 {
                    return None;
                }
                axes[usize::from(tag == Tag::YResolution)] =
                    Some(numerator as f32 / denominator as f32);
            }
            _ => {}
        }
    }
    density::tiff_units(unit, [axes[0]?, axes[1]?])
}
