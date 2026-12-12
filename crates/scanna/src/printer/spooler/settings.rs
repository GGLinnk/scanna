use windows::{
    Win32::Graphics::{
        Gdi::{
            DEVMODEW, DM_COPIES, DM_IN_BUFFER, DM_ORIENTATION, DM_OUT_BUFFER, DMORIENT_LANDSCAPE,
            DMORIENT_PORTRAIT,
        },
        Printing::{
            ClosePrinter, DocumentPropertiesW, GetPrinterW, OpenPrinterW, PRINTER_HANDLE,
            PRINTER_INFO_2W,
        },
    },
    core::PCWSTR,
};

use crate::printer::{Orientation, PrinterError};

use super::{
    buffer::SpoolBuffer,
    discovery::{PRINTER_DETAILS_LEVEL, supports_direct_print},
    job::last_error,
    system_error,
};

// DocumentProperties returns IDOK when its output settings are initialized.
const SETTINGS_OK: i32 = 1;

struct QueueHandle(PRINTER_HANDLE);

impl Drop for QueueHandle {
    fn drop(&mut self) {
        // This handle was returned by OpenPrinterW and is owned by this worker.
        let _ = unsafe { ClosePrinter(self.0) };
    }
}

pub(super) fn configure(
    name: PCWSTR,
    orientation: Orientation,
) -> Result<SpoolBuffer, PrinterError> {
    let mut handle = PRINTER_HANDLE::default();
    // The calling worker owns the valid, terminated printer name.
    unsafe { OpenPrinterW(name, &mut handle, None) }
        .map_err(system_error("open the selected printer"))?;
    let handle = QueueHandle(handle);
    check_port(handle.0)?;
    // A zero mode queries size without invoking the driver's properties UI.
    let size = unsafe { DocumentPropertiesW(None, handle.0, name, None, None, 0) };
    if size < std::mem::size_of::<DEVMODEW>() as i32 {
        return Err(last_error("read the printer settings size"));
    }
    let mut mode = SpoolBuffer::allocate(size as usize);
    let output = mode.ptr::<DEVMODEW>();
    let result =
        unsafe { DocumentPropertiesW(None, handle.0, name, Some(output), None, DM_OUT_BUFFER.0) };
    if result != SETTINGS_OK {
        return Err(last_error("read the printer defaults"));
    }

    let requested = match orientation {
        Orientation::PrinterDefault => None,
        Orientation::Portrait => Some(DMORIENT_PORTRAIT as i16),
        Orientation::Landscape => Some(DMORIENT_LANDSCAPE as i16),
    };
    // DocumentProperties initialized the driver-specific DEVMODE buffer.
    let defaults = unsafe { &mut *output };
    let supports_copies = defaults.dmFields.contains(DM_COPIES);
    if let Some(requested) = requested {
        if !defaults.dmFields.contains(DM_ORIENTATION) {
            return Err(PrinterError::Orientation);
        }
        defaults.Anonymous1.Anonymous1.dmOrientation = requested;
    }
    if supports_copies {
        defaults.Anonymous1.Anonymous1.dmCopies = 1;
    }

    if supports_copies || requested.is_some() {
        let flags = (DM_IN_BUFFER | DM_OUT_BUFFER).0;
        // The driver validates the updated settings in place without displaying a window.
        let result =
            unsafe { DocumentPropertiesW(None, handle.0, name, Some(output), Some(output), flags) };
        if result != SETTINGS_OK {
            return Err(last_error("apply the printer settings"));
        }
        if requested.is_some_and(
            |requested| unsafe { (*output).Anonymous1.Anonymous1.dmOrientation } != requested,
        ) {
            return Err(PrinterError::Orientation);
        }
    }
    Ok(mode)
}

fn check_port(handle: PRINTER_HANDLE) -> Result<(), PrinterError> {
    let mut needed = 0;
    // Query the size first and then read the current port for this specific queue.
    let _ = unsafe { GetPrinterW(handle, PRINTER_DETAILS_LEVEL, None, &mut needed) };
    if needed == 0 {
        return Err(last_error("read the selected printer port"));
    }
    let mut buffer = SpoolBuffer::allocate(needed as usize);
    unsafe {
        GetPrinterW(
            handle,
            PRINTER_DETAILS_LEVEL,
            Some(buffer.bytes()),
            &mut needed,
        )
    }
    .map_err(system_error("read the selected printer port"))?;
    let entry = unsafe { &*buffer.ptr::<PRINTER_INFO_2W>() };
    if !supports_direct_print(entry)
        || super::state::condition(entry.Status, entry.Attributes).rejects_jobs()
    {
        return Err(PrinterError::QueueUnavailable);
    }
    Ok(())
}
