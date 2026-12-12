use objc2::{msg_send, rc::Retained, runtime::Bool};
use objc2_foundation::{NSData, NSObject};

use super::raster::{Band, Layout};

pub(super) fn copy(band: &NSObject) -> Result<Band, &'static str> {
    // Image Capture owns the NSData until its callback returns.
    unsafe {
        let data: Option<Retained<NSData>> = msg_send![band, dataBuffer];
        let data = data.ok_or("The scanner returned a band without pixels.")?;
        let width: usize = msg_send![band, fullImageWidth];
        let height: usize = msg_send![band, fullImageHeight];
        let first: usize = msg_send![band, dataStartRow];
        let rows: usize = msg_send![band, dataNumRows];
        let channels: usize = msg_send![band, numComponents];
        let pixel_bits: usize = msg_send![band, bitsPerPixel];
        let endian: Bool = msg_send![band, isBigEndian];
        let depth: usize = msg_send![band, bitsPerComponent];
        let kind: usize = msg_send![band, pixelDataType];
        let layout =
            Layout::new(kind, depth).ok_or("The scanner returned an unsupported pixel format.")?;
        if channels != layout.channels() || pixel_bits != channels * depth {
            return Err("The scanner returned an unsupported channel layout.");
        }
        let stride: usize = msg_send![band, bytesPerRow];
        let data_size: usize = msg_send![band, dataSize];
        let required = rows
            .checked_mul(stride)
            .ok_or("The scanner band is too large.")?;
        if data_size < required || data.len() < required {
            return Err("The scanner returned a truncated band.");
        }
        let as_u32 =
            |number| u32::try_from(number).map_err(|_| "The scanner dimensions are too large.");
        Ok(Band {
            size: [as_u32(width)?, as_u32(height)?],
            first: as_u32(first)?,
            rows: as_u32(rows)?,
            layout,
            stride,
            big_endian: endian.as_bool(),
            bytes: data.to_vec(),
        })
    }
}
