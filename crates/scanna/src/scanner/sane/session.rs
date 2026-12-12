use std::ffi::{CStr, CString};

use crate::scanner::ScannerError;

use super::api::{Api, Handle, check};

pub(super) struct Session<'a> {
    pub(super) api: &'a Api,
    pub(super) handle: Handle,
}

impl<'a> Session<'a> {
    pub(super) fn open(api: &'a Api, id: &str) -> Result<Self, ScannerError> {
        let name = CString::new(id).map_err(|_| ScannerError::SourceMissing)?;
        let mut handle = std::ptr::null_mut();
        // The device name came from sane_get_devices.
        check(
            unsafe { (api.open)(name.as_ptr(), &mut handle) },
            "open the selected scanner",
        )?;
        Ok(Self { api, handle })
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // The active acquisition is released before closing the session.
        unsafe {
            (self.api.cancel)(self.handle);
            (self.api.close)(self.handle);
        }
    }
}

pub(super) fn text(value: *const std::ffi::c_char) -> String {
    if value.is_null() {
        String::new()
    } else {
        // The caller supplies a string owned by SANE during the current operation.
        unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned()
    }
}
