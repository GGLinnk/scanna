//! Persist an open end by name so a numeric size can never expand to the full bed.

use super::ScanArea;
use serde::{Deserialize, Deserializer, Serializer, de::Error};

const EDGE: &str = "max";

pub(super) fn serialize<S: Serializer>(size: &f32, serializer: S) -> Result<S::Ok, S::Error> {
    if *size == ScanArea::TO_EDGE {
        serializer.serialize_str(EDGE)
    } else {
        serializer.serialize_f32(*size)
    }
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Length {
        Millimeters(f32),
        Keyword(String),
    }
    match Length::deserialize(deserializer)? {
        Length::Keyword(name) if name == EDGE => Ok(ScanArea::TO_EDGE),
        Length::Millimeters(mm) if mm.is_finite() && mm != ScanArea::TO_EDGE => Ok(mm),
        _ => Err(D::Error::custom("Expected a finite length or max")),
    }
}
