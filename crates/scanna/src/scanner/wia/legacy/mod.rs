//! WIA 1.0 uses a root source selector and memory bitmap callbacks.
//! Select this path before acquisition so a failing transfer can never feed a second sheet.

mod callback;
mod defaults;
mod mode;
mod transfer;

use super::{driver_error, properties};
use crate::scanner::{Scanner, ScannerError, Source};
use mode::Mode;
use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            IWiaDevMgr, IWiaItem, IWiaPropertyStorage, WIA_DPS_DOCUMENT_HANDLING_CAPABILITIES,
            WIA_DPS_DOCUMENT_HANDLING_SELECT, WIA_IPA_DATATYPE, WIA_IPA_FULL_ITEM_NAME,
            WIA_IPS_BRIGHTNESS, WIA_IPS_CONTRAST, WIA_IPS_XRES, WiaDevMgr, WiaItemTypeImage,
            WiaItemTypeTransfer,
        },
        System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance},
    },
    core::{BSTR, Interface},
};

pub(super) use transfer::acquire;

pub(super) fn selected(source: &str) -> bool {
    source.starts_with(defaults::PREFIX)
}

pub(super) fn manager() -> Result<IWiaDevMgr, ScannerError> {
    // All callers initialize their own COM apartment before requesting the manager.
    unsafe { CoCreateInstance(&WiaDevMgr, None, CLSCTX_LOCAL_SERVER) }.map_err(ScannerError::Open)
}

fn connect(id: &str) -> Result<IWiaItem, ScannerError> {
    // Pass the exact scanner ID without prompting for a device.
    unsafe { manager()?.CreateDevice(&BSTR::from(id)) }
        .map_err(driver_error("connect to the legacy scanner"))
}

fn capabilities(root: &IWiaPropertyStorage) -> u32 {
    properties::integer(root, WIA_DPS_DOCUMENT_HANDLING_CAPABILITIES)
        .or_else(|_| properties::integer(root, WIA_DPS_DOCUMENT_HANDLING_SELECT))
        .unwrap_or_default() as u32
}

pub(super) fn sources(scanner: &Scanner) -> Result<Vec<Source>, ScannerError> {
    let root = connect(&scanner.id)?;
    let props = root
        .cast()
        .map_err(driver_error("read legacy device properties"))?;
    let caps = capabilities(&props);
    // Each child describes a transferable image. The root decides which tray supplies it.
    let items = unsafe { root.EnumChildItems() }.map_err(driver_error("list legacy scan items"))?;
    let mut list = Vec::new();
    loop {
        let mut next = None;
        let mut count = 0;
        // The enumerator writes at most one owned interface pointer.
        unsafe { items.Next(1, &mut next, &mut count) }
            .map_err(driver_error("read a legacy scan item"))?;
        let Some(item) = next else { break };
        let flags = unsafe { item.GetItemType() }
            .map_err(driver_error("read the legacy item type"))? as u32;
        let image = WiaItemTypeTransfer | WiaItemTypeImage;
        if flags & image != image {
            continue;
        }
        let storage = item
            .cast()
            .map_err(driver_error("read legacy item properties"))?;
        let name = properties::string(&storage, WIA_IPA_FULL_ITEM_NAME)
            .map_err(driver_error("read the legacy scan item name"))?
            .display()
            .to_string();
        for mode in [Mode::Platen, Mode::Feeder, Mode::Duplex] {
            if mode.available(caps) {
                list.push(Source {
                    id: mode.id(&name),
                    label: format!("{} · WIA 1", mode.label()),
                    feeder: mode != Mode::Platen,
                    duplex: mode == Mode::Duplex,
                    resolution: properties::control(&storage, WIA_IPS_XRES),
                    color: properties::control(&storage, WIA_IPA_DATATYPE),
                    brightness: properties::control(&storage, WIA_IPS_BRIGHTNESS),
                    contrast: properties::control(&storage, WIA_IPS_CONTRAST),
                });
            }
        }
    }
    Ok(list)
}
