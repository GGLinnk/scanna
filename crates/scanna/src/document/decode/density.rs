use std::io::{BufRead, Seek};

use image::metadata::Orientation;
use tiff::{
    decoder::{Decoder, ifd::Value},
    tags::{ResolutionUnit, Tag},
};

const CENTIMETERS_PER_INCH: f32 = 2.54;
const METERS_PER_INCH: f32 = 0.0254;

pub(super) fn oriented(dpi: Option<[f32; 2]>, orientation: Orientation) -> Option<[f32; 2]> {
    dpi.map(|[x, y]| match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => [y, x],
        _ => [x, y],
    })
}

pub(super) fn png(reader: impl BufRead + Seek) -> Option<[f32; 2]> {
    let header = png::Decoder::new(reader).read_info().ok()?;
    let dimensions = header.info().pixel_dims?;
    (dimensions.unit == png::Unit::Meter).then_some([
        dimensions.xppu as f32 * METERS_PER_INCH,
        dimensions.yppu as f32 * METERS_PER_INCH,
    ])
}

pub(super) fn jfif(mut reader: impl BufRead) -> Option<[f32; 2]> {
    // The JFIF APP0 header immediately follows the JPEG start-of-image marker.
    let mut header = [0; 18];
    reader.read_exact(&mut header).ok()?;
    let [
        0xff,
        0xd8,
        0xff,
        0xe0,
        len_hi,
        len_lo,
        b'J',
        b'F',
        b'I',
        b'F',
        0,
        _major,
        _minor,
        unit,
        x_hi,
        x_lo,
        y_hi,
        y_lo,
    ] = header
    else {
        return None;
    };
    if u16::from_be_bytes([len_hi, len_lo]) < 16 {
        return None;
    }
    let scale = match unit {
        1 => 1.0,
        2 => CENTIMETERS_PER_INCH,
        _ => return None,
    };
    Some([[x_hi, x_lo], [y_hi, y_lo]].map(|bytes| f32::from(u16::from_be_bytes(bytes)) * scale))
}

pub(super) fn tiff(reader: &mut Decoder<impl std::io::Read + Seek>) -> Option<[f32; 2]> {
    let unit = reader
        .find_tag_unsigned::<u16>(Tag::ResolutionUnit)
        .ok()?
        .unwrap_or(ResolutionUnit::Inch.to_u16());
    let rational = |value| match value {
        Value::Rational(n, d) if n != 0 && d != 0 => Some(n as f32 / d as f32),
        _ => None,
    };
    let x = rational(reader.get_tag(Tag::XResolution).ok()?)?;
    let y = rational(reader.get_tag(Tag::YResolution).ok()?)?;
    tiff_units(unit, [x, y])
}

pub(super) fn tiff_units(unit: u16, density: [f32; 2]) -> Option<[f32; 2]> {
    match ResolutionUnit::from_u16(unit)? {
        ResolutionUnit::Inch => Some(density),
        ResolutionUnit::Centimeter => Some(density.map(|value| value * CENTIMETERS_PER_INCH)),
        _ => None,
    }
}
