use std::str::FromStr;

#[derive(Clone, Copy)]
pub(in crate::cli) enum Quality {
    Automatic,
    Jpeg(u8),
}

impl FromStr for Quality {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.eq_ignore_ascii_case("auto") {
            return Ok(Self::Automatic);
        }
        match value.parse() {
            Ok(level @ 1..=100) => Ok(Self::Jpeg(level)),
            _ => Err("Use auto or a JPEG quality from 1 through 100"),
        }
    }
}
