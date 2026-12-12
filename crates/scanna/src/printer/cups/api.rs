use std::ffi::{CStr, c_char, c_int, c_void};

use libloading::Library;
use std::sync::OnceLock;

use crate::printer::PrinterError;

#[cfg(target_os = "linux")]
const LIBRARY: &str = "libcups.so.2";
#[cfg(target_os = "macos")]
const LIBRARY: &str = "/usr/lib/libcups.2.dylib";

#[repr(C)]
pub(super) struct CupOption {
    pub(super) name: *mut c_char,
    pub(super) value: *mut c_char,
}

#[repr(C)]
pub(super) struct Destination {
    pub(super) name: *mut c_char,
    pub(super) instance: *mut c_char,
    pub(super) is_default: c_int,
    pub(super) count: c_int,
    pub(super) options: *mut CupOption,
}

type PasswordCallback = unsafe extern "C" fn(
    *const c_char,
    *mut c_void,
    *const c_char,
    *const c_char,
    *mut c_void,
) -> *const c_char;

pub(super) struct Api {
    pub(super) get_dests: unsafe extern "C" fn(*mut *mut Destination) -> c_int,
    pub(super) free_dests: unsafe extern "C" fn(c_int, *mut Destination),
    pub(super) add_option:
        unsafe extern "C" fn(*const c_char, *const c_char, c_int, *mut *mut CupOption) -> c_int,
    pub(super) get_option:
        unsafe extern "C" fn(*const c_char, c_int, *const CupOption) -> *const c_char,
    pub(super) free_options: unsafe extern "C" fn(c_int, *mut CupOption),
    pub(super) print_file: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        c_int,
        *const CupOption,
    ) -> c_int,
    last_error: unsafe extern "C" fn() -> *const c_char,
}

impl Api {
    pub(super) fn load() -> Result<Self, PrinterError> {
        // These symbols use libcups's public C ABI.
        unsafe {
            // CUPS registers thread-local destructors. They still run after the job returns.
            // Keep the module resident while configuring the password callback on each worker.
            static RESIDENT: OnceLock<Library> = OnceLock::new();
            if RESIDENT.get().is_none() {
                let handle = Library::new(LIBRARY).map_err(PrinterError::CupsLibrary)?;
                let _ = RESIDENT.set(handle);
            }
            let library = RESIDENT.get().ok_or_else(|| PrinterError::Cups {
                action: "load CUPS",
                reason: "The print library was not initialized".into(),
            })?;
            let set_password_callback = *library
                .get::<unsafe extern "C" fn(Option<PasswordCallback>, *mut c_void)>(
                    b"cupsSetPasswordCB2\0",
                )
                .map_err(PrinterError::CupsLibrary)?;
            set_password_callback(Some(no_password), std::ptr::null_mut());
            Ok(Self {
                get_dests: *library
                    .get(b"cupsGetDests\0")
                    .map_err(PrinterError::CupsLibrary)?,
                free_dests: *library
                    .get(b"cupsFreeDests\0")
                    .map_err(PrinterError::CupsLibrary)?,
                add_option: *library
                    .get(b"cupsAddOption\0")
                    .map_err(PrinterError::CupsLibrary)?,
                get_option: *library
                    .get(b"cupsGetOption\0")
                    .map_err(PrinterError::CupsLibrary)?,
                free_options: *library
                    .get(b"cupsFreeOptions\0")
                    .map_err(PrinterError::CupsLibrary)?,
                print_file: *library
                    .get(b"cupsPrintFile\0")
                    .map_err(PrinterError::CupsLibrary)?,
                last_error: *library
                    .get(b"cupsLastErrorString\0")
                    .map_err(PrinterError::CupsLibrary)?,
            })
        }
    }

    pub(super) fn error(&self, action: &'static str) -> PrinterError {
        let value = unsafe { (self.last_error)() };
        let reason = if value.is_null() {
            "The print service did not provide details.".into()
        } else {
            // CUPS owns the error string until its next API call on this thread.
            unsafe { CStr::from_ptr(value) }
                .to_string_lossy()
                .into_owned()
        };
        PrinterError::Cups { action, reason }
    }
}

unsafe extern "C" fn no_password(
    _prompt: *const c_char,
    _connection: *mut c_void,
    _method: *const c_char,
    _resource: *const c_char,
    _data: *mut c_void,
) -> *const c_char {
    std::ptr::null()
}
