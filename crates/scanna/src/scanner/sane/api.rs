use std::ffi::{c_char, c_int, c_void};

use libloading::Library;

use crate::scanner::ScannerError;

// SANE initialization and shutdown apply to the process, including other devices.
static SESSION: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(target_os = "linux")]
const LIBRARY: &str = "libsane.so.1";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(super) const LIBRARY: &str = "/opt/homebrew/opt/sane-backends/lib/libsane.1.dylib";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
pub(super) const LIBRARY: &str = "/usr/local/opt/sane-backends/lib/libsane.1.dylib";

pub(super) type Handle = *mut c_void;
type Auth = unsafe extern "C" fn(*const c_char, *mut c_char, *mut c_char);

pub(super) const GOOD: i32 = 0;
pub(super) const UNSUPPORTED: i32 = 1;
pub(super) const CANCELLED: i32 = 2;
pub(super) const INVALID: i32 = 4;
pub(super) const EOF: i32 = 5;
pub(super) const NO_DOCS: i32 = 7;

#[repr(C)]
pub(super) struct Device {
    pub(super) name: *const c_char,
    pub(super) vendor: *const c_char,
    pub(super) model: *const c_char,
    pub(super) kind: *const c_char,
}

#[repr(C)]
pub(super) struct Descriptor {
    pub(super) name: *const c_char,
    pub(super) title: *const c_char,
    pub(super) desc: *const c_char,
    pub(super) kind: c_int,
    pub(super) unit: c_int,
    pub(super) size: c_int,
    pub(super) cap: c_int,
    pub(super) constraint_type: c_int,
    pub(super) constraint: *const c_void,
}

#[repr(C)]
#[derive(Default)]
pub(super) struct Parameters {
    pub(super) format: c_int,
    pub(super) last_frame: c_int,
    pub(super) bytes_per_line: c_int,
    pub(super) pixels_per_line: c_int,
    pub(super) lines: c_int,
    pub(super) depth: c_int,
}

pub(super) struct Api {
    pub(super) get_devices: unsafe extern "C" fn(*mut *const *const Device, c_int) -> c_int,
    pub(super) open: unsafe extern "C" fn(*const c_char, *mut Handle) -> c_int,
    pub(super) close: unsafe extern "C" fn(Handle),
    pub(super) descriptor: unsafe extern "C" fn(Handle, c_int) -> *const Descriptor,
    pub(super) control:
        unsafe extern "C" fn(Handle, c_int, c_int, *mut c_void, *mut c_int) -> c_int,
    pub(super) start: unsafe extern "C" fn(Handle) -> c_int,
    pub(super) parameters: unsafe extern "C" fn(Handle, *mut Parameters) -> c_int,
    pub(super) read: unsafe extern "C" fn(Handle, *mut u8, c_int, *mut c_int) -> c_int,
    pub(super) cancel: unsafe extern "C" fn(Handle),
    exit: unsafe extern "C" fn(),
    initialized: bool,
    _library: Library,
    _session: std::sync::MutexGuard<'static, ()>,
}

impl Api {
    pub(super) fn load() -> Result<Self, ScannerError> {
        let guard = match SESSION.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Err(ScannerError::Busy),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        };
        // All symbols below use the SANE public C ABI.
        unsafe {
            #[cfg(windows)]
            let library = super::windows::load()?;
            #[cfg(not(windows))]
            let library = Library::new(LIBRARY).map_err(ScannerError::SaneLibrary)?;
            let init = *library
                .get::<unsafe extern "C" fn(*mut c_int, Option<Auth>) -> c_int>(b"sane_init\0")
                .map_err(ScannerError::SaneLibrary)?;
            let mut loaded = Self {
                get_devices: *library
                    .get(b"sane_get_devices\0")
                    .map_err(ScannerError::SaneLibrary)?,
                open: *library
                    .get(b"sane_open\0")
                    .map_err(ScannerError::SaneLibrary)?,
                close: *library
                    .get(b"sane_close\0")
                    .map_err(ScannerError::SaneLibrary)?,
                descriptor: *library
                    .get(b"sane_get_option_descriptor\0")
                    .map_err(ScannerError::SaneLibrary)?,
                control: *library
                    .get(b"sane_control_option\0")
                    .map_err(ScannerError::SaneLibrary)?,
                start: *library
                    .get(b"sane_start\0")
                    .map_err(ScannerError::SaneLibrary)?,
                parameters: *library
                    .get(b"sane_get_parameters\0")
                    .map_err(ScannerError::SaneLibrary)?,
                read: *library
                    .get(b"sane_read\0")
                    .map_err(ScannerError::SaneLibrary)?,
                cancel: *library
                    .get(b"sane_cancel\0")
                    .map_err(ScannerError::SaneLibrary)?,
                exit: *library
                    .get(b"sane_exit\0")
                    .map_err(ScannerError::SaneLibrary)?,
                initialized: false,
                _library: library,
                _session: guard,
            };
            let status = init(std::ptr::null_mut(), None);
            if status != GOOD {
                return Err(ScannerError::Sane {
                    action: "initialize scanner access",
                    status,
                });
            }
            loaded.initialized = true;
            Ok(loaded)
        }
    }
}

impl Drop for Api {
    fn drop(&mut self) {
        // All device handles have been closed before shutting down SANE.
        if self.initialized {
            unsafe { (self.exit)() };
        }
    }
}

pub(super) fn check(status: i32, action: &'static str) -> Result<(), ScannerError> {
    if status == GOOD {
        Ok(())
    } else {
        Err(ScannerError::Sane { action, status })
    }
}
