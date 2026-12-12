//! Resolve both edges in device units so fractional origins never lose a column or row.

use super::{MILLIMETERS_PER_INCH, ScanArea, ScannerError};

pub(super) fn millimeters(pixels: u32, resolution: f32) -> f32 {
    (f64::from(pixels) * MILLIMETERS_PER_INCH / f64::from(resolution)) as f32
}

fn pixel(mm: f32, dpi: f32) -> Result<u32, ScannerError> {
    let value = (f64::from(mm) * f64::from(dpi) / MILLIMETERS_PER_INCH).round();
    if !(0.0..=f64::from(i32::MAX)).contains(&value) {
        return Err(ScannerError::Area);
    }
    Ok(value as u32)
}

fn axis(offset: f32, length: f32, dpi: f32) -> Result<(u32, Option<u32>), ScannerError> {
    let start = pixel(offset, dpi)?;
    if length == ScanArea::TO_EDGE {
        return Ok((start, None));
    }
    let end = pixel(offset + length, dpi)?;
    if start >= end {
        return Err(ScannerError::Area);
    }
    Ok((start, Some(end - start)))
}

impl ScanArea {
    /// Returns each axis as an offset and an optional length in pixels.
    ///
    /// The horizontal axis comes first. A missing length extends to the device edge.
    ///
    /// # Errors
    ///
    /// Rejects invalid offsets, resolutions, empty intervals and oversized coordinates.
    pub fn pixel_axes(self, [x, y]: [f32; 2]) -> Result<[(u32, Option<u32>); 2], ScannerError> {
        if !self.valid() || ![x, y].iter().all(|dpi| dpi.is_finite() && *dpi > 0.) {
            return Err(ScannerError::Area);
        }
        Ok([
            axis(self.left, self.width, x)?,
            axis(self.top, self.height, y)?,
        ])
    }

    /// Converts the origin and size to integer device units at the specified resolution.
    ///
    /// # Errors
    ///
    /// Invalid or empty dimensions, invalid resolutions and oversized coordinates fail.
    /// Use [Self::pixels_within] if the area extends to a device edge.
    pub fn pixels(self, dpi: [f32; 2]) -> Result<[u32; 4], ScannerError> {
        let [(x, Some(width)), (y, Some(height))] = self.pixel_axes(dpi)? else {
            return Err(ScannerError::Area);
        };
        Ok([x, y, width, height])
    }

    /// Returns the left offset, top offset, width and height in a raster of the given size.
    ///
    /// Resolve this for each page when the source dimensions can change during a job.
    ///
    /// # Errors
    ///
    /// Rejects empty, invalid or out-of-range rectangles without clipping a fixed dimension.
    pub fn pixels_within(self, size: [u32; 2], dpi: [f32; 2]) -> Result<[u32; 4], ScannerError> {
        let [(x, width), (y, height)] = self.pixel_axes(dpi)?;
        let fit = |start: u32, length: Option<u32>, limit: u32| {
            let room = limit.checked_sub(start).ok_or(ScannerError::Area)?;
            let pixels = length.unwrap_or(room);
            if pixels == 0 || pixels > room || pixels > i32::MAX as u32 - start {
                return Err(ScannerError::Area);
            }
            Ok(pixels)
        };
        Ok([x, y, fit(x, width, size[0])?, fit(y, height, size[1])?])
    }

    /// Changes only the supplied lengths at the given scan resolution, keeping both offsets.
    ///
    /// Leave an axis unset to preserve the original measurement or [Self::TO_EDGE].
    ///
    /// # Errors
    ///
    /// Rejects zero or unrepresentable pixel lengths and invalid resolutions.
    pub fn with_pixel_size(
        mut self,
        size: [Option<u32>; 2],
        dpi: [f32; 2],
    ) -> Result<Self, ScannerError> {
        for (extent, pixels, resolution) in [
            (&mut self.width, size[0], dpi[0]),
            (&mut self.height, size[1], dpi[1]),
        ] {
            if let Some(pixels) = pixels {
                *extent = millimeters(pixels, resolution);
            }
        }
        let actual = self.pixel_axes(dpi)?;
        if size
            .into_iter()
            .zip(actual)
            .any(|(given, (_, length))| given.is_some() && given != length)
        {
            return Err(ScannerError::Area);
        }
        Ok(self)
    }
}
