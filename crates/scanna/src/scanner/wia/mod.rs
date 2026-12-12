mod apartment;
mod discovery;
mod duplex;
mod legacy;
mod properties;
mod transfer;

pub(super) use discovery::{discover, sources};
pub(super) use transfer::acquire;

use windows::Win32::{
    Devices::ImageAcquisition::{IWiaDevMgr2, WiaDevMgr2},
    System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance},
};

use crate::scanner::ScannerError;

fn manager() -> Result<IWiaDevMgr2, ScannerError> {
    // The calling worker has initialized its COM apartment.
    unsafe { CoCreateInstance(&WiaDevMgr2, None, CLSCTX_LOCAL_SERVER) }.map_err(ScannerError::Open)
}

fn driver_error(action: &'static str) -> impl FnOnce(windows::core::Error) -> ScannerError {
    move |source| ScannerError::Driver { action, source }
}
