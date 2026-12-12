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
    let [x, y, width, height] = area.pixels(dpi)?.map(|value| value as i32);
    let bounds = [
        (WIA_IPS_XPOS, WIA_IPS_XEXTENT, x, width),
        (WIA_IPS_YPOS, WIA_IPS_YEXTENT, y, height),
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
