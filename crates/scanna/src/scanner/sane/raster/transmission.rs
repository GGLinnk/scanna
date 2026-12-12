//! Validate [SANE frame headers](https://sane-project.gitlab.io/standard/api.html#sane-get-parameters) before reading a band.

use super::{BLUE, Frame, GRAY, GREEN, Parameters, RED, RGB, RGB_CHANNELS, ScannerError};

impl Parameters {
    pub(super) fn channels(&self) -> usize {
        if self.format == RGB { RGB_CHANNELS } else { 1 }
    }

    fn validate(&self, previous: &[Frame]) -> Result<(), ScannerError> {
        let planes = match self.format {
            GRAY | RGB => 1,
            RED | GREEN | BLUE => RGB_CHANNELS,
            _ => return Err(ScannerError::Raster),
        };
        if previous.len() >= planes
            || (self.last_frame != 0) != (previous.len() + 1 == planes)
            || self.pixels_per_line <= 0
            || self.lines < -1
            || self.lines == 0
        {
            return Err(ScannerError::Raster);
        }
        let width = self.pixels_per_line as usize;
        let channel_bytes = match self.depth {
            1 => Some(width.div_ceil(u8::BITS as usize)),
            8 => Some(width),
            16 => width.checked_mul(size_of::<u16>()),
            _ => None,
        };
        let row_bytes = channel_bytes
            .and_then(|bytes| bytes.checked_mul(self.channels()))
            .ok_or(ScannerError::Raster)?;
        let stride = usize::try_from(self.bytes_per_line).map_err(|_| ScannerError::Raster)?;
        if stride < row_bytes {
            return Err(ScannerError::Raster);
        }
        for frame in previous {
            let (w, h, _) = frame.dimensions()?;
            if frame.params.last_frame != 0
                || frame.params.format == self.format
                || frame.params.depth != self.depth
                || w != self.pixels_per_line as u32
                || (self.lines > 0 && h != self.lines as u32)
            {
                return Err(ScannerError::Raster);
            }
        }
        Ok(())
    }
}

impl Frame {
    pub(in crate::scanner::sane) fn begin(
        params: Parameters,
        previous: &[Self],
    ) -> Result<Self, ScannerError> {
        params.validate(previous)?;
        Ok(Self {
            params,
            bytes: Vec::new(),
        })
    }

    pub(in crate::scanner::sane) fn append(&mut self, data: &[u8]) -> Result<(), ScannerError> {
        let size = self
            .bytes
            .len()
            .checked_add(data.len())
            .ok_or(ScannerError::Raster)?;
        if self.params.lines > 0 {
            let limit = (self.params.lines as usize)
                .checked_mul(self.params.bytes_per_line as usize)
                .ok_or(ScannerError::Raster)?;
            if size > limit {
                return Err(ScannerError::Raster);
            }
        }
        self.bytes
            .try_reserve(data.len())
            .map_err(|_| ScannerError::Raster)?;
        self.bytes.extend_from_slice(data);
        Ok(())
    }
}
