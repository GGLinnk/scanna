use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use objc2::{class, msg_send, rc::Retained};
use objc2_foundation::{NSArray, NSObject, NSString};

use crate::scanner::{Scanner, ScannerError};

use super::{
    delegate::{Delegate, Events},
    main_thread::{self, MainObject},
    run_loop,
};

#[link(name = "ImageCaptureCore", kind = "framework")]
unsafe extern "C" {}

const SCANNER_MASK: usize = 0x0002;
const ALL_LOCATIONS_MASK: usize = 0x0f00;
const BROWSE_TIME: Duration = Duration::from_secs(3);

pub(super) struct Browser {
    object: MainObject,
    _delegate: MainObject,
}

impl Browser {
    pub(super) fn start() -> Self {
        main_thread::run(|| {
            let delegate = Delegate::new(Arc::new(Mutex::new(Events::default())));
            // Image Capture objects and their delegate are retained on the main thread.
            let object: Retained<NSObject> = unsafe { msg_send![class!(ICDeviceBrowser), new] };
            unsafe {
                let _: () = msg_send![&object, setDelegate: &*delegate];
                let _: () =
                    msg_send![&object, setBrowsedDeviceTypeMask: SCANNER_MASK | ALL_LOCATIONS_MASK];
                let _: () = msg_send![&object, start];
            }
            Self {
                object: MainObject::retain(object),
                _delegate: MainObject::retain(delegate.into_super()),
            }
        })
    }

    pub(super) fn enumerate(&self) -> Vec<Scanner> {
        let until = Instant::now() + BROWSE_TIME;
        while Instant::now() < until {
            run_loop::tick();
        }
        self.object.with(|browser| {
            devices(browser)
                .into_iter()
                .filter_map(|device| {
                    let id = device_id(&device)?;
                    // This retained device was returned by the browser.
                    let name: Option<Retained<NSString>> = unsafe { msg_send![&device, name] };
                    let label = name
                        .map(|name| name.to_string())
                        .unwrap_or_else(|| id.clone());
                    Some(Scanner { id, label })
                })
                .collect()
        })
    }

    pub(super) fn find(&self, id: &str) -> Result<MainObject, ScannerError> {
        run_loop::wait(BROWSE_TIME, "find the selected scanner", || {
            self.object.with(|browser| {
                devices(browser)
                    .into_iter()
                    .find(|device| device_id(device).as_deref() == Some(id))
                    .map(MainObject::retain)
            })
        })
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.object.with(|browser| {
            // Stop delivery while the original browser and delegate are still alive.
            unsafe {
                let _: () = msg_send![browser, stop];
            }
        });
    }
}

fn devices(browser: &NSObject) -> Vec<Retained<NSObject>> {
    // The returned array retains its Image Capture device objects.
    let devices: Option<Retained<NSArray<NSObject>>> = unsafe { msg_send![browser, devices] };
    devices.map(|devices| devices.to_vec()).unwrap_or_default()
}

fn device_id(device: &NSObject) -> Option<String> {
    // The device object is retained by its caller.
    let id: Option<Retained<NSString>> = unsafe { msg_send![device, UUIDString] };
    id.map(|id| id.to_string())
}
