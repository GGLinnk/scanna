use std::str::FromStr;

#[derive(Clone, Copy)]
pub(in crate::cli) struct Quality {
    pub(in crate::cli) level: Option<u8>,
}

impl FromStr for Quality {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.eq_ignore_ascii_case("auto") {
            return Ok(Self { level: None });
        }
        match value.parse() {
            Ok(level) if scanna::ExportSettings::QUALITY_RANGE.contains(&level) => {
                Ok(Self { level: Some(level) })
            }
            _ => Err("Use auto or a quality from 1 through 100"),
        }
    }
}
