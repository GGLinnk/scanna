use windows::Win32::Devices::ImageAcquisition::{
    ALL_PAGES, IWiaPropertyStorage, WIA_COMPRESSION_NONE, WIA_IPA_COMPRESSION, WIA_IPA_DATATYPE,
    WIA_IPA_FORMAT, WIA_IPS_BRIGHTNESS, WIA_IPS_CONTRAST, WIA_IPS_PAGES, WIA_IPS_XRES,
    WIA_IPS_YRES, WiaImgFmt_BMP, WiaImgFmt_MEMORYBMP,
};

use crate::scanner::{ScanRequest, ScannerError};

use super::super::{driver_error, properties};

pub(super) fn apply(
    storage: &IWiaPropertyStorage,
    request: &ScanRequest,
    feeder: bool,
) -> Result<(), ScannerError> {
    configure(storage, request, feeder, &WiaImgFmt_BMP)
}

pub(in crate::scanner::wia) fn memory(
    storage: &IWiaPropertyStorage,
    request: &ScanRequest,
) -> Result<(), ScannerError> {
    configure(storage, request, false, &WiaImgFmt_MEMORYBMP)
}

fn configure(
    storage: &IWiaPropertyStorage,
    request: &ScanRequest,
    feeder: bool,
    format: &windows::core::GUID,
) -> Result<(), ScannerError> {
    for (id, value, action) in [
        (WIA_IPA_DATATYPE, request.color, "apply the color mode"),
        (
            WIA_IPS_XRES,
            request.resolution,
            "apply the horizontal resolution",
        ),
        (WIA_IPS_BRIGHTNESS, request.brightness, "apply brightness"),
        (WIA_IPS_CONTRAST, request.contrast, "apply contrast"),
        (
            WIA_IPS_PAGES,
            feeder.then_some(request.page_limit.unwrap_or(ALL_PAGES) as i32),
            "enable feeder batch scanning",
        ),
    ] {
        if let Some(value) = value
            && properties::integer(storage, id).ok() != Some(value)
        {
            properties::write_int(storage, id, value).map_err(driver_error(action))?;
        }
        if id == WIA_IPS_XRES
            && let Some(value) = value
            && let Some(vertical) = properties::control(storage, WIA_IPS_YRES)
        {
            let resolution = vertical.values.nearest(value);
            if resolution != vertical.current {
                properties::write_int(storage, WIA_IPS_YRES, resolution)
                    .map_err(driver_error("apply the vertical resolution"))?;
            }
        }
    }
    if let Some(area) = request.area {
        apply_area(storage, area)?;
    }
    // BMP is the interoperable WIA transfer format for scanner sources.
    properties::write_guid(storage, WIA_IPA_FORMAT, format)
        .map_err(driver_error("configure the scanner transfer format"))?;
    let uncompressed = WIA_COMPRESSION_NONE as i32;
    if let Some(compression) = properties::control(storage, WIA_IPA_COMPRESSION)
        && compression.current != uncompressed
        && compression.values.nearest(uncompressed) == uncompressed
    {
        properties::write_int(storage, WIA_IPA_COMPRESSION, uncompressed)
            .map_err(driver_error("request uncompressed scan rows"))?;
    }
    if feeder
        && let Some(pages) = request.page_limit
        && properties::integer(storage, WIA_IPS_PAGES).ok() != Some(pages as i32)
    {
        return Err(ScannerError::PageLimit);
    }
    Ok(())
}

fn apply_area(storage: &IWiaPropertyStorage, area: crate::ScanArea) -> Result<(), ScannerError> {
    use windows::Win32::Devices::ImageAcquisition::{
        WIA_IPS_XEXTENT, WIA_IPS_XPOS, WIA_IPS_YEXTENT, WIA_IPS_YPOS,
    };
    let read = |id| properties::integer(storage, id).map_err(driver_error("read scanner geometry"));
    let dpi = [read(WIA_IPS_XRES)? as f32, read(WIA_IPS_YRES)? as f32];
    let [(x, width), (y, height)] = area.pixel_axes(dpi)?;
    let axis = |position, extent, origin: u32, length: Option<u32>| -> Result<_, ScannerError> {
        let start = origin as i32;
        let size = if let Some(length) = length {
            length as i32
        } else {
            // The extent range depends on both resolution and position.
            if read(position)? != 0 {
                properties::write_int(storage, position, 0).map_err(driver_error(
                    "reset the scan origin before measuring the bed",
                ))?;
            }
            let control = properties::control(storage, extent).ok_or(ScannerError::Area)?;
            remaining(&control.values, start)?
        };
        Ok((position, extent, start, size))
    };
    let bounds = [
        axis(WIA_IPS_XPOS, WIA_IPS_XEXTENT, x, width)?,
        axis(WIA_IPS_YPOS, WIA_IPS_YEXTENT, y, height)?,
    ];
    for (pos, size, offset, length) in bounds {
        let changes = if length < read(size)? {
            [(size, length), (pos, offset)]
        } else {
            [(pos, offset), (size, length)]
        };
        for (id, value) in changes {
            if read(id)? != value {
                properties::write_int(storage, id, value)
                    .map_err(driver_error("set scanner geometry"))?;
            }
        }
    }
    for (pos, size, offset, length) in bounds {
        if read(pos)? != offset || read(size)? != length {
            return Err(ScannerError::Area);
        }
    }
    Ok(())
}

fn remaining(values: &crate::scanner::Values, offset: i32) -> Result<i32, ScannerError> {
    use crate::scanner::Values;
    let limit = values
        .nearest(i32::MAX)
        .checked_sub(offset)
        .ok_or(ScannerError::Area)?;
    match values {
        Values::Range { min, step, .. } if limit >= *min && *min >= 0 => {
            let step = (*step).max(1);
            Ok(min + (limit - min) / step * step)
        }
        Values::List(list) => list
            .iter()
            .copied()
            .filter(|&value| value <= limit)
            .max()
            .ok_or(ScannerError::Area),
        _ => Err(ScannerError::Area),
    }
    .and_then(|length| (length > 0).then_some(length).ok_or(ScannerError::Area))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::Values;

    #[test]
    fn open_extents_respect_scanner_increments_and_keep_the_offset() {
        let stepped = Values::Range {
            min: 4,
            max: 35,
            step: 4,
        };
        assert_eq!(remaining(&stepped, 0).unwrap(), 32);
        assert_eq!(remaining(&stepped, 5).unwrap(), 24);
        assert!(remaining(&stepped, 29).is_err());
        let list = Values::List(vec![80, 120, 10, 50]);
        assert_eq!(remaining(&list, 20).unwrap(), 80);
        assert!(remaining(&list, 111).is_err());
        assert!(remaining(&Values::List(vec![]), 0).is_err());
    }
}
