//! Validate [SANE frame headers](https://sane-project.gitlab.io/standard/api.html#sane-get-parameters) before reading a band.

use super::constants::GROWTH_FACTOR;
use super::{
    BLUE, Frame, GRAY, GREEN, Parameters, RED, RGB, RGB_CHANNELS, SanePageLimit, ScannerError,
};

use crate::scanner::{PageLimitExceeded, ScanLimitExceeded, acquisition::limits::Usage};

#[derive(Clone, Copy)]
pub(super) enum RowLimit {
    Page(SanePageLimit),
    Scan(ScanLimitExceeded),
    Image(PageLimitExceeded),
}

impl RowLimit {
    fn exceeded(self) -> ScannerError {
        match self {
            Self::Page(limit) => limit.exceeded(),
            Self::Scan(limit) => limit.into(),
            Self::Image(limit) => limit.into(),
        }
    }
}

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
        page_limit: SanePageLimit,
        usage: Option<Usage>,
    ) -> Result<Self, ScannerError> {
        params.validate(previous)?;
        let stride = params.bytes_per_line as u64;
        let width = params.pixels_per_line as u64;
        // A single color plane will become part of a complete RGB image.
        let channels = if params.format == GRAY {
            1
        } else {
            RGB_CHANNELS as u64
        };
        let sample_bytes = if params.depth == u16::BITS as i32 {
            size_of::<u16>() as u64
        } else {
            1
        };
        let decoded_stride = width * channels * sample_bytes;
        let decoded_rows = page_limit.bytes() / decoded_stride;
        let remaining = previous
            .iter()
            .try_fold(page_limit.bytes(), |remaining, frame| {
                remaining
                    .checked_sub(frame.bytes.len() as u64)
                    .ok_or_else(|| page_limit.exceeded())
            })?;
        // Reserve only whole rows. A partial read of the next row is already too large.
        let mut rows = decoded_rows.min(remaining / stride);
        let mut bound = RowLimit::Page(page_limit);
        // Charge only decoded pixels to the acquisition, even for padded planar input.
        if let Some(usage) = usage {
            let available_rows = usage.remaining()? / decoded_stride;
            // Each color plane contributes input bytes. They share the same pixel grid.
            let page = usage.page;
            let prior = page_limit.bytes() - remaining;
            let input_rows = page.bytes.get().saturating_sub(prior) / stride;
            let pixel_rows = page.pixels.get() / width;
            if input_rows < rows {
                rows = input_rows;
                bound = RowLimit::Image(PageLimitExceeded::Input(page.bytes));
            }
            if pixel_rows < rows {
                rows = pixel_rows;
                bound = RowLimit::Image(PageLimitExceeded::Pixels(page.pixels));
            }
            if available_rows < rows {
                rows = available_rows;
                let (limits, _, _) = usage.policy();
                bound = RowLimit::Scan(ScanLimitExceeded::Decoded(limits.mebibytes));
            }
        }
        let expected = if let Some(first) = previous.first() {
            u64::from(first.dimensions()?.1)
        } else {
            u64::try_from(params.lines).unwrap_or(1)
        };
        if rows < expected {
            return Err(bound.exceeded());
        }
        Ok(Self {
            params,
            bytes: Vec::new(),
            bound,
            capacity: rows * stride,
        })
    }

    pub(in crate::scanner::sane) fn append(&mut self, chunk: &[u8]) -> Result<(), ScannerError> {
        let size = self
            .bytes
            .len()
            .checked_add(chunk.len())
            .ok_or(ScannerError::Raster)?;
        if self.params.lines > 0 {
            let declared = self.params.lines as u64 * self.params.bytes_per_line as u64;
            if size as u64 > declared {
                return Err(ScannerError::Raster);
            }
        }
        if size as u64 > self.capacity {
            return Err(self.bound.exceeded());
        }
        if size > self.bytes.capacity() {
            let ceiling = usize::try_from(self.capacity).unwrap_or(usize::MAX);
            let growth = self.bytes.capacity().saturating_mul(GROWTH_FACTOR);
            let target = size.max(growth.min(ceiling));
            self.bytes
                .try_reserve_exact(target - self.bytes.len())
                .map_err(|_| ScannerError::Raster)?;
        }
        self.bytes.extend_from_slice(chunk);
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
            let mut frame = Frame::begin(params, &frames, SanePageLimit::DEFAULT, None).unwrap();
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
        let mut frame =
            Frame::begin(header(BLUE, false), &[], SanePageLimit::DEFAULT, None).unwrap();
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
                Frame::begin(params, &[], SanePageLimit::DEFAULT, None),
                Err(ScannerError::Raster)
            ));
        }
    }

    #[test]
    fn a_plane_cannot_change_shape_or_repeat_a_channel() {
        let mut red = Frame::begin(header(RED, false), &[], SanePageLimit::DEFAULT, None).unwrap();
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
                Frame::begin(params, &frames, SanePageLimit::DEFAULT, None),
                Err(ScannerError::Raster)
            ));
        }
        let mut blue =
            Frame::begin(header(BLUE, false), &frames, SanePageLimit::DEFAULT, None).unwrap();
        blue.append(&[8, 7]).unwrap();
        let [red] = frames;
        let frames = [red, blue];
        assert!(matches!(
            Frame::begin(header(GREEN, false), &frames, SanePageLimit::DEFAULT, None),
            Err(ScannerError::Raster)
        ));
        assert!(Frame::begin(header(GREEN, true), &frames, SanePageLimit::DEFAULT, None).is_ok());
    }

    fn one_mib() -> SanePageLimit {
        SanePageLimit {
            mebibytes: 1.try_into().unwrap(),
        }
    }

    fn assert_too_large<T>(transfer: Result<T, ScannerError>) {
        let Err(error) = transfer else {
            panic!("Accepted an oversized side")
        };
        assert_eq!(error.sane_page_limit(), Some(one_mib()));
    }

    #[test]
    fn known_height_checks_input_padding_and_unpacked_pixels_before_the_first_read() {
        for params in [
            Parameters {
                lines: 2,
                bytes_per_line: 524289,
                ..header(GRAY, true)
            },
            Parameters {
                pixels_per_line: 1024,
                bytes_per_line: 128,
                lines: 1025,
                depth: 1,
                ..header(GRAY, true)
            },
            Parameters {
                pixels_per_line: 512,
                bytes_per_line: 1024,
                lines: 342,
                depth: 16,
                ..header(RED, false)
            },
            Parameters {
                pixels_per_line: i32::MAX,
                bytes_per_line: 805306368,
                lines: i32::MAX,
                depth: 1,
                ..header(RGB, true)
            },
            Parameters {
                bytes_per_line: i32::MAX,
                lines: -1,
                ..header(GRAY, true)
            },
        ] {
            assert_too_large(Frame::begin(params, &[], one_mib(), None));
        }
        let edge = Parameters {
            lines: 512,
            pixels_per_line: 1024,
            bytes_per_line: 2048,
            depth: 16,
            ..header(GRAY, true)
        };
        let frame = Frame::begin(edge, &[], one_mib(), None).unwrap();
        assert_eq!(frame.capacity, 1_048_576);
        assert!(frame.bytes.is_empty());
    }

    #[test]
    fn scan_allowance_uses_the_unpacked_depth_of_the_next_row() {
        let limits = crate::ScanLimits {
            mebibytes: one_mib().mebibytes,
            ..Default::default()
        };
        let mut usage = Usage::new(limits, crate::PageLimits::DEFAULT, true);
        usage.admit(limits.bytes() - 12).unwrap();
        for (format, depth, width, row_bytes) in [(GRAY, 1, 6, 1), (BLUE, 16, 1, 2), (RGB, 8, 2, 6)]
        {
            let make = |height| {
                Frame::begin(
                    Parameters {
                        pixels_per_line: width,
                        bytes_per_line: row_bytes,
                        depth,
                        lines: height,
                        ..header(format, format != BLUE)
                    },
                    &[],
                    SanePageLimit::DEFAULT,
                    Some(usage),
                )
            };
            let expected = Some(ScanLimitExceeded::Decoded(limits.mebibytes));
            assert_eq!(make(3).err().unwrap().scan_limit(), expected);
            for height in [2, -1] {
                let mut frame = make(height).unwrap();
                let bytes = vec![2; row_bytes as usize * 2];
                frame.append(&bytes).unwrap();
                assert_eq!(frame.capacity, bytes.len() as u64);
                if height == -1 {
                    assert_eq!(frame.append(&[1]).unwrap_err().scan_limit(), expected);
                }
                assert_eq!(frame.bytes, bytes);
            }
        }
    }

    #[test]
    fn padded_planes_count_bytes_together_and_share_the_same_pixels() {
        let limits = crate::PageLimits {
            bytes: 18.try_into().unwrap(),
            pixels: 4.try_into().unwrap(),
        };
        let mut frames = Vec::new();
        for channel in [GREEN, RED, BLUE] {
            let start = |limits| {
                let mut params = header(channel, channel == BLUE);
                params.bytes_per_line = 3;
                params.lines = 2;
                Frame::begin(
                    params,
                    &frames,
                    SanePageLimit::DEFAULT,
                    Some(Usage::new(Default::default(), limits, true)),
                )
            };
            if channel == BLUE {
                let smaller = crate::PageLimits {
                    bytes: 17.try_into().unwrap(),
                    ..limits
                };
                let error = start(smaller).err().unwrap();
                assert_eq!(
                    error.page_size_limit(),
                    Some(PageLimitExceeded::Input(smaller.bytes))
                );
            }
            let mut frame = start(limits).unwrap();
            frame.append(&[1, 2, 0, 3, 4, 0]).unwrap();
            frames.push(frame);
        }
        assert_eq!(decode(&frames).unwrap().into_rgb8().dimensions(), (2, 2));
    }

    #[test]
    fn one_more_row_exceeds_the_pixel_limit_even_for_packed_input() {
        let limits = crate::PageLimits {
            pixels: 16.try_into().unwrap(),
            ..Default::default()
        };
        let begin = |lines| {
            let mut params = header(GRAY, true);
            params.pixels_per_line = 8;
            params.depth = 1;
            params.bytes_per_line = 2;
            params.lines = lines;
            Frame::begin(
                params,
                &[],
                SanePageLimit::DEFAULT,
                Some(Usage::new(Default::default(), limits, true)),
            )
        };
        let expected = Some(PageLimitExceeded::Pixels(limits.pixels));
        assert_eq!(begin(3).err().unwrap().page_size_limit(), expected);
        let mut unknown = begin(-1).unwrap();
        unknown.append(&[1, 0, 2, 0]).unwrap();
        assert_eq!(
            unknown.append(&[1]).unwrap_err().page_size_limit(),
            expected
        );
        assert_eq!(unknown.bytes, [1, 0, 2, 0]);
    }

    #[test]
    fn an_unknown_height_cannot_start_a_row_beyond_either_limit() {
        for (depth, stride) in [(1, 128), (8, 1024), (8, 2048)] {
            let params = Parameters {
                lines: -1,
                pixels_per_line: 1024,
                bytes_per_line: stride,
                depth,
                ..header(GRAY, true)
            };
            let mut frame = Frame::begin(params, &[], one_mib(), None).unwrap();
            let rows = if stride == 2048 { 512 } else { 1024 };
            let length = rows * stride as usize;
            frame.append(&vec![19; length - 1]).unwrap();
            frame.append(&[7]).unwrap();
            assert_too_large(frame.append(&[13]));
            assert_eq!(frame.bytes.len(), length);
            assert_eq!(frame.bytes.last(), Some(&7));
            assert!(frame.bytes.capacity() <= length);
            assert_eq!(frame.dimensions().unwrap().1 as usize, rows);
        }
    }

    #[test]
    fn the_page_budget_includes_previous_padded_planes_even_with_unknown_height() {
        let mut frames = Vec::new();
        for channel in [GREEN, RED] {
            let params = Parameters {
                bytes_per_line: 262144,
                lines: -1,
                ..header(channel, false)
            };
            let mut frame = Frame::begin(params, &frames, one_mib(), None).unwrap();
            frame.append(&vec![70; 262144]).unwrap();
            frames.push(frame);
        }
        let blue = |stride| Parameters {
            bytes_per_line: stride,
            lines: -1,
            ..header(BLUE, true)
        };
        assert_too_large(Frame::begin(blue(524289), &frames, one_mib(), None));
        let mut last = Frame::begin(blue(524288), &frames, one_mib(), None).unwrap();
        last.append(&vec![255; 524288]).unwrap();
        assert_too_large(last.append(&[71]));
        frames.push(last);
        assert_eq!(
            decode(&frames).unwrap().as_bytes(),
            &[70, 70, 255, 70, 70, 255]
        );
    }

    #[test]
    fn separated_words_keep_native_order_depth_and_padding_across_rows() {
        let mut frames = Vec::new();
        for (channel, base) in [(BLUE, 61000_u16), (RED, 3), (GREEN, 9123)] {
            let params = Parameters {
                bytes_per_line: 5,
                lines: 2,
                depth: 16,
                ..header(channel, channel == GREEN)
            };
            let mut frame = Frame::begin(params, &frames, one_mib(), None).unwrap();
            for offset in [0, 2] {
                for addition in [offset, offset + 1] {
                    frame.append(&(base + addition).to_ne_bytes()).unwrap();
                }
                frame.append(&[255]).unwrap();
            }
            frames.push(frame);
        }
        let image = decode(&frames).unwrap();
        assert_eq!(
            image.as_rgb16().unwrap().as_raw(),
            &[
                3, 9123, 61000, 4, 9124, 61001, 5, 9125, 61002, 6, 9126, 61003
            ]
        );
    }
}
