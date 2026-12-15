use scanna::PageLimits;
use std::num::ParseIntError;

/// Identifies which page setting needs attention.
#[derive(Debug)]
pub(in crate::desktop) enum InvalidPageField {
    Bytes(ParseIntError),
    Pixels(ParseIntError),
}

/// Preserve unfinished values without changing the limits of an active request.
pub(in crate::desktop) struct PageFields {
    pub bytes: String,
    pub pixels: String,
}

impl From<PageLimits> for PageFields {
    fn from(limits: PageLimits) -> Self {
        Self {
            bytes: limits.bytes.to_string(),
            pixels: limits.pixels.to_string(),
        }
    }
}

impl PageFields {
    pub(in crate::desktop) fn limits(&self) -> Result<PageLimits, InvalidPageField> {
        Ok(PageLimits {
            bytes: self.bytes.trim().parse().map_err(InvalidPageField::Bytes)?,
            pixels: self
                .pixels
                .trim()
                .parse()
                .map_err(InvalidPageField::Pixels)?,
        })
    }
}
