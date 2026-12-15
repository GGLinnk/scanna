use scanna::ScanLimits;
use std::num::ParseIntError;

/// Identifies the first field that needs a correction.
#[derive(Debug)]
pub(in crate::desktop) enum InvalidScanField {
    Sides(ParseIntError),
    Mebibytes(ParseIntError),
}

/// Preserve both draft values while the operator is editing either field.
pub(in crate::desktop) struct ScanFields {
    pub sides: String,
    pub mebibytes: String,
}

impl From<ScanLimits> for ScanFields {
    fn from(limits: ScanLimits) -> Self {
        Self {
            sides: limits.sides.to_string(),
            mebibytes: limits.mebibytes.to_string(),
        }
    }
}

impl ScanFields {
    pub(in crate::desktop) fn limits(&self) -> Result<ScanLimits, InvalidScanField> {
        Ok(ScanLimits {
            sides: self.sides.trim().parse().map_err(InvalidScanField::Sides)?,
            mebibytes: self
                .mebibytes
                .trim()
                .parse()
                .map_err(InvalidScanField::Mebibytes)?,
        })
    }
}
