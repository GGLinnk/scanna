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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::sane::raster::decode;

    fn header(format: i32, last: bool) -> Parameters {
        Parameters {
            format,
            pixels_per_line: 2,
            bytes_per_line: 2,
            lines: 1,
            depth: 8,
            last_frame: last.into(),
        }
    }

    #[test]
    fn an_unknown_height_accepts_partial_chunks_and_reordered_planes() {
        let mut frames = Vec::new();
        for (format, value) in [(GREEN, 7), (BLUE, 9), (RED, 3)] {
            let mut params = header(format, format == RED);
            params.lines = -1;
            let mut frame = Frame::begin(params, &frames).unwrap();
            frame.append(&[value]).unwrap();
            frame.append(&[value + 1]).unwrap();
            frames.push(frame);
        }
        let page = decode(&frames).unwrap().into_rgb8();
        assert_eq!(page.as_raw(), &[3, 7, 9, 4, 8, 10]);
    }

    #[test]
    fn an_empty_tray_cannot_hide_a_missing_plane() {
        use crate::scanner::sane::{NO_DOCS, check_frame_start};

        assert!(matches!(
            check_frame_start(NO_DOCS, &[]),
            Err(ScannerError::FeederEmpty)
        ));
        let mut frame = Frame::begin(header(BLUE, false), &[]).unwrap();
        frame.append(&[8, 7]).unwrap();
        assert!(matches!(
            check_frame_start(NO_DOCS, &[frame]),
            Err(ScannerError::Sane {
                status: NO_DOCS,
                ..
            })
        ));
    }

    #[test]
    fn invalid_headers_stop_before_the_first_read() {
        for params in [
            header(GRAY, false),
            header(RGB, true),
            header(BLUE, true),
            header(99, true),
            Parameters {
                lines: -2,
                ..header(GRAY, true)
            },
            Parameters {
                lines: 0,
                ..header(GRAY, true)
            },
            Parameters {
                depth: 12,
                ..header(GRAY, true)
            },
            Parameters {
                depth: 16,
                ..header(GRAY, true)
            },
            Parameters {
                pixels_per_line: 9,
                bytes_per_line: 5,
                depth: 1,
                ..header(RGB, true)
            },
        ] {
            assert!(matches!(
                Frame::begin(params, &[]),
                Err(ScannerError::Raster)
            ));
        }
    }

    #[test]
    fn a_plane_cannot_change_shape_or_repeat_a_channel() {
        let mut red = Frame::begin(header(RED, false), &[]).unwrap();
        red.append(&[1, 2]).unwrap();
        assert!(matches!(red.append(&[3]), Err(ScannerError::Raster)));
        let frames = [red];
        for params in [
            header(RED, false),
            header(GRAY, true),
            header(GREEN, true),
            Parameters {
                lines: 2,
                ..header(GREEN, false)
            },
            Parameters {
                pixels_per_line: 1,
                ..header(GREEN, false)
            },
            Parameters {
                depth: 1,
                ..header(BLUE, false)
            },
        ] {
            assert!(matches!(
                Frame::begin(params, &frames),
                Err(ScannerError::Raster)
            ));
        }
        let mut blue = Frame::begin(header(BLUE, false), &frames).unwrap();
        blue.append(&[8, 7]).unwrap();
        let [red] = frames;
        let frames = [red, blue];
        assert!(matches!(
            Frame::begin(header(GREEN, false), &frames),
            Err(ScannerError::Raster)
        ));
        assert!(Frame::begin(header(GREEN, true), &frames).is_ok());
    }
}
