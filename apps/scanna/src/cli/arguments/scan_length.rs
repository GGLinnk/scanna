//! Override acquisition dimensions independently of any later image resizing.

use anyhow::{Context, Result};
use scanna::ScanArea;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ScanLength {
    ToEdge,
    Millimeters(f32),
    Pixels(u32),
}

impl std::str::FromStr for ScanLength {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim().to_ascii_lowercase();
        if value == "max" {
            return Ok(Self::ToEdge);
        }
        if let Some(mm) = value.strip_suffix("mm") {
            return mm
                .trim_end()
                .parse::<f32>()
                .ok()
                .filter(|&value| value > 0. && value < ScanArea::TO_EDGE)
                .map(Self::Millimeters)
                .ok_or("Use a positive length in millimeters");
        }
        value
            .strip_suffix("px")
            .unwrap_or(&value)
            .trim_end()
            .parse::<u32>()
            .ok()
            .filter(|&value| value > 0)
            .map(Self::Pixels)
            .ok_or("Use a positive pixel count, a length such as 80mm or max")
    }
}

impl ScanLength {
    pub(in crate::cli) fn apply(
        bounds: Option<ScanArea>,
        lengths: [Option<Self>; 2],
        resolution: Option<i32>,
    ) -> Result<Option<ScanArea>> {
        if lengths == [None, None] {
            return Ok(bounds);
        }
        let mut area = bounds.unwrap_or(ScanArea::FULL);
        let mut pixels = [None, None];
        for ((target, length), requested) in [&mut area.width, &mut area.height]
            .into_iter()
            .zip(lengths)
            .zip(&mut pixels)
        {
            match length {
                None => {}
                Some(Self::ToEdge) => *target = ScanArea::TO_EDGE,
                Some(Self::Millimeters(mm)) => *target = mm,
                Some(Self::Pixels(px)) => *requested = Some(px),
            }
        }
        if pixels != [None, None] {
            let dpi = resolution.context(
                "Pixel coordinates need a known scan resolution. Use millimeters for this source.",
            )?;
            area = area.with_pixel_size(pixels, [dpi as f32; 2])?;
        }
        Ok(Some(area))
    }
}
