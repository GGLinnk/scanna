use std::{ffi::CStr, slice};

use crate::printer::{PrintQueue, Printer, PrinterError};

use super::api::{Api, Destination};

pub(super) struct Destinations<'a> {
    api: &'a Api,
    count: i32,
    ptr: *mut Destination,
}

impl<'a> Destinations<'a> {
    pub(super) fn read(api: &'a Api) -> Result<Self, PrinterError> {
        let mut ptr = std::ptr::null_mut();
        // The returned allocation is owned by CUPS and released by Drop.
        let count = unsafe { (api.get_dests)(&mut ptr) };
        if count < 0 {
            return Err(api.error("list printers"));
        }
        Ok(Self { api, count, ptr })
    }

    pub(super) fn printers(&self) -> Vec<PrintQueue> {
        if self.count <= 0 || self.ptr.is_null() {
            return Vec::new();
        }
        // The destination list is valid for this owner's lifetime.
        let items = unsafe { slice::from_raw_parts(self.ptr, self.count as usize) };
        items
            .iter()
            .filter_map(|item| {
                if item.name.is_null() || !item.instance.is_null() {
                    return None;
                }
                let option = |key: &CStr| {
                    // CUPS owns the option value for the lifetime of this destination list.
                    let value =
                        unsafe { (self.api.get_option)(key.as_ptr(), item.count, item.options) };
                    (!value.is_null()).then(|| unsafe { CStr::from_ptr(value) })
                };
                if let Some(uri) = option(c"device-uri")
                    && [b"file:".as_slice(), b"fax:", b"cups-pdf:"]
                        .iter()
                        .any(|prefix| uri.to_bytes().starts_with(prefix))
                {
                    return None;
                }
                let text = |key| option(key).and_then(|value| value.to_str().ok());
                let name = unsafe { CStr::from_ptr(item.name) }
                    .to_string_lossy()
                    .into_owned();
                Some(PrintQueue {
                    printer: Printer {
                        name,
                        is_default: item.is_default != 0,
                    },
                    state: super::state::condition(
                        text(c"printer-is-accepting-jobs"),
                        text(c"printer-state"),
                        text(c"printer-state-reasons"),
                    ),
                    jobs: text(c"queued-job-count").and_then(|value| value.parse().ok()),
                })
            })
            .collect()
    }
}

impl Drop for Destinations<'_> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // This is the original destination array and count returned by CUPS.
            unsafe { (self.api.free_dests)(self.count, self.ptr) };
        }
    }
}
