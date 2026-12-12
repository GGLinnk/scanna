//! Resolve physical acquisition geometry after the source has negotiated its DPI.

use anyhow::{Context, Result};
use scanna::ScanArea;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ScanBounds {
    Full,
    Physical(ScanArea),
    Pixels([u32; 4]),
}

impl ScanBounds {
    pub(in crate::cli) fn resolve(self, resolution: Option<i32>) -> Result<Option<ScanArea>> {
        match self {
            Self::Full => Ok(None),
            Self::Physical(area) => Ok(Some(area)),
            Self::Pixels(bounds) => {
                let dpi = resolution.context("Pixel coordinates need a known scan resolution. Use millimeters for this source.")?;
                Ok(Some(ScanArea::from_pixels(bounds, [dpi as f32; 2])?))
            }
        }
    }
}

impl std::str::FromStr for ScanBounds {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim().to_ascii_lowercase();
        if value == "full" {
            return Ok(Self::Full);
        }
        fn components(text: &str) -> Vec<&str> {
            text.split(',').map(str::trim).collect()
        }
        if let Some(pixels) = value.strip_suffix("px") {
            let values = components(pixels);
            let [left, top, width, height] = values.as_slice() else {
                return Err("Use left,top,width,heightpx");
            };
            let pixel = |s: &str| {
                s.parse::<u32>()
                    .map_err(|_| "Use whole nonnegative pixel coordinates")
            };
            let width = pixel(width)?;
            let height = pixel(height)?;
            if width == 0 || height == 0 {
                return Err("Use a positive width and height in pixels");
            }
            return Ok(Self::Pixels([pixel(left)?, pixel(top)?, width, height]));
        }
        let millimeters = |s: &str| s.parse().map_err(|_| "Use distances in millimeters");
        let length = |s: &str| {
            if s == "max" {
                Ok(ScanArea::TO_EDGE)
            } else {
                let value = millimeters(s)?;
                (value < ScanArea::TO_EDGE)
                    .then_some(value)
                    .ok_or("Use a finite length or max")
            }
        };
        let sheet = |s: &str| {
            let name = s.strip_suffix("-landscape").unwrap_or(s);
            let paper = super::paper(name)
                .map_err(|_| "Use a standard size such as a4, a6-landscape, WIDTHxHEIGHT or left,top,width,height")?;
            let area = ScanArea::from_paper(paper)
                .map_err(|_| "Use full for the entire bed or choose a positive scan size")?;
            Ok::<_, Self::Err>(if name != s && area.height > area.width {
                area.transposed()
            } else {
                area
            })
        };
        let values = components(&value);
        let area = match values.as_slice() {
            [size] => sheet(size)?,
            [left, top, size] => ScanArea {
                left: millimeters(left)?,
                top: millimeters(top)?,
                ..sheet(size)?
            },
            [left, top, width, height] => ScanArea {
                left: millimeters(left)?,
                top: millimeters(top)?,
                width: length(width)?,
                height: length(height)?,
            },
            _ => return Err("Use a sheet size or left,top,width,height"),
        };
        area.valid()
            .then_some(Self::Physical(area))
            .ok_or("Use nonnegative offsets and positive dimensions")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scanna::PaperFormat;

    #[test]
    fn named_and_numeric_scans_share_the_same_physical_coordinates() {
        let resolve = |value: &str| {
            value
                .parse::<ScanBounds>()
                .unwrap()
                .resolve(Some(150))
                .unwrap()
        };
        assert_eq!(resolve(" full "), None);
        assert_eq!(resolve("148x105-landscape"), resolve("a6-landscape"));
        for name in ["A3", "a4", "A5", "a6", "letter", "legal"] {
            let paper = super::super::paper(name).unwrap();
            let portrait = resolve(name).unwrap();
            assert_eq!(portrait.paper_format(), paper);
            assert_eq!(
                resolve(&format!("{name}-LANDSCAPE")),
                Some(portrait.transposed())
            );
        }
        assert_eq!(resolve("12.7, 0, A6-landscape"), resolve("12.7,0,148,105"));
        assert_eq!(resolve("150,75,300,150 px"), resolve("25.4,12.7,50.8x25.4"));
        assert_eq!(resolve("210x297").unwrap().paper_format(), PaperFormat::A4);
        assert!(
            "1,2,3,4px"
                .parse::<ScanBounds>()
                .unwrap()
                .resolve(None)
                .is_err()
        );
        for invalid in [
            "original",
            "a44",
            "0x0",
            "-1,0,A5",
            "1.5,2,3,4px",
            "A4px",
            "1,2,0,4px",
            "1,2",
            "0,0,NaN,10",
        ] {
            assert!(invalid.parse::<ScanBounds>().is_err(), "{invalid}");
        }
    }
}
