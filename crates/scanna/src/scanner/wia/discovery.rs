use windows::{
    Win32::Devices::ImageAcquisition::{
        IWiaItem2, IWiaPropertyStorage, WIA_CATEGORY_FEEDER, WIA_CATEGORY_FILM,
        WIA_CATEGORY_FLATBED, WIA_DEVINFO_ENUM_LOCAL, WIA_DIP_DEV_ID, WIA_DIP_DEV_NAME,
        WIA_DIP_DEV_TYPE, WIA_IPA_DATATYPE, WIA_IPA_FULL_ITEM_NAME, WIA_IPA_ITEM_NAME,
        WIA_IPS_BRIGHTNESS, WIA_IPS_CONTRAST, WIA_IPS_XRES, WiaItemTypeImage, WiaItemTypeTransfer,
    },
    core::{BSTR, Interface},
};

use crate::scanner::{Scanner, ScannerError, Source};

use super::{apartment::Apartment, driver_error, duplex, manager, properties};

// GET_STIDEVICE_TYPE extracts the major device type from the high word.
const STI_DEVICE_TYPE_SCANNER: u16 = 1;

pub(in crate::scanner) fn discover() -> Result<Vec<Scanner>, ScannerError> {
    let _apartment = Apartment::initialize()?;
    let manager = manager()?;
    // Local enumeration includes scanners registered with the Windows imaging service.
    let items = unsafe { manager.EnumDeviceInfo(WIA_DEVINFO_ENUM_LOCAL as i32) }
        .map_err(driver_error("list scanners"))?;
    let mut scanners = Vec::new();
    loop {
        let mut item = None;
        let mut fetched = 0;
        unsafe { items.Next(1, &mut item, &mut fetched) }
            .map_err(driver_error("read scanner list"))?;
        let Some(item) = item else { break };
        let kind = properties::integer(&item, WIA_DIP_DEV_TYPE)
            .map_err(driver_error("read scanner type"))?;
        if (kind as u32 >> u16::BITS) as u16 == STI_DEVICE_TYPE_SCANNER {
            let id = properties::string(&item, WIA_DIP_DEV_ID)
                .map_err(driver_error("read scanner ID"))?;
            let name = properties::string(&item, WIA_DIP_DEV_NAME)
                .map_err(driver_error("read scanner name"))?;
            scanners.push(Scanner {
                id: id.display().to_string(),
                label: name.display().to_string(),
            });
        }
    }
    scanners.sort_by(|left, right| left.label.cmp(&right.label));
    Ok(scanners)
}

pub(in crate::scanner) fn sources(scanner: &Scanner) -> Result<Vec<Source>, ScannerError> {
    let _apartment = Apartment::initialize()?;
    let root = connect(&scanner.id)?;
    // WIA 2.0 exposes acquisition sources as children of the scanner root.
    let items = unsafe { root.EnumChildItems(None) }.map_err(driver_error("list scan sources"))?;
    let mut sources = Vec::new();
    loop {
        let mut item = None;
        let mut fetched = 0;
        unsafe { items.Next(1, &mut item, &mut fetched) }
            .map_err(driver_error("read scan sources"))?;
        let Some(item) = item else { break };
        let category =
            unsafe { item.GetItemCategory() }.map_err(driver_error("read source category"))?;
        let item_type =
            unsafe { item.GetItemType() }.map_err(driver_error("read source type"))? as u32;
        let is_flatbed = category == WIA_CATEGORY_FLATBED;
        let is_feeder = category == WIA_CATEGORY_FEEDER;
        let is_film = category == WIA_CATEGORY_FILM;
        let is_image_transfer = item_type & (WiaItemTypeImage | WiaItemTypeTransfer)
            == WiaItemTypeImage | WiaItemTypeTransfer;
        if !is_flatbed && !is_feeder && !is_film && !is_image_transfer {
            continue;
        }
        let props: IWiaPropertyStorage = item
            .cast()
            .map_err(driver_error("open scan source settings"))?;
        let id = properties::string(&props, WIA_IPA_FULL_ITEM_NAME)
            .map_err(driver_error("read source ID"))?;
        let label = if is_flatbed {
            "Flatbed".to_owned()
        } else if is_feeder {
            "Document feeder".to_owned()
        } else if is_film {
            "Film".to_owned()
        } else {
            properties::string(&props, WIA_IPA_ITEM_NAME)
                .map_err(driver_error("read source name"))?
                .display()
                .to_string()
        };
        let source = Source {
            id: id.display().to_string(),
            label,
            feeder: is_feeder,
            resolution: properties::control(&props, WIA_IPS_XRES),
            color: properties::control(&props, WIA_IPA_DATATYPE),
            brightness: properties::control(&props, WIA_IPS_BRIGHTNESS),
            contrast: properties::control(&props, WIA_IPS_CONTRAST),
        };
        let two_sided = if is_feeder && duplex::supported(&props) {
            Some(Source {
                id: duplex::source_id(&source.id),
                label: "Document feeder (two-sided)".to_owned(),
                ..source.clone()
            })
        } else {
            None
        };
        sources.push(source);
        sources.extend(two_sided);
    }
    Ok(sources)
}

pub(super) fn connect(id: &str) -> Result<IWiaItem2, ScannerError> {
    // The unique ID came from WIA's device enumeration.
    unsafe { manager()?.CreateDevice(0, &BSTR::from(id)) }
        .map_err(driver_error("connect to the scanner"))
}
