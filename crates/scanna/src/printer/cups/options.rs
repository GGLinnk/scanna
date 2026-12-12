use std::ffi::CStr;

use crate::printer::PrinterError;

use super::api::{Api, CupOption};

pub(super) struct Options<'a> {
    api: &'a Api,
    pub(super) count: i32,
    pub(super) ptr: *mut CupOption,
}

impl<'a> Options<'a> {
    pub(super) fn new(api: &'a Api) -> Self {
        Self {
            api,
            count: 0,
            ptr: std::ptr::null_mut(),
        }
    }

    pub(super) fn add(&mut self, label: &CStr, value: &CStr) -> Result<(), PrinterError> {
        // libcups copies both strings and owns the resized array.
        let count = unsafe {
            (self.api.add_option)(label.as_ptr(), value.as_ptr(), self.count, &mut self.ptr)
        };
        if count <= self.count {
            return Err(self.api.error("prepare the print options"));
        }
        self.count = count;
        Ok(())
    }
}

impl Drop for Options<'_> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // This is the allocation managed by cupsAddOption.
            unsafe { (self.api.free_options)(self.count, self.ptr) };
        }
    }
}
