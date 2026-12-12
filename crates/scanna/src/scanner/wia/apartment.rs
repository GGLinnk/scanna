use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use crate::scanner::ScannerError;

pub(super) struct Apartment;

impl Apartment {
    pub(super) fn initialize() -> Result<Self, ScannerError> {
        // The acquisition worker owns this apartment until all COM values are dropped.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(ScannerError::Initialize)?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // A successful CoInitializeEx call must be balanced on its calling thread.
        unsafe { CoUninitialize() };
    }
}
