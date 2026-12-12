mod events;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use objc2::{AnyThread, DefinedClass, define_class, msg_send, rc::Retained, runtime::Bool};
use objc2_foundation::{NSError, NSObject, NSObjectProtocol, NSURL};

pub(super) use self::events::Events;

define_class!(
    // All delegate callbacks write owned copies of the event under the mutex.
    #[unsafe(super(NSObject))]
    #[name = "ScannaImageCaptureDelegate"]
    #[ivars = Arc<Mutex<Events>>]
    pub(super) struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        #[unsafe(method(deviceBrowser:didAddDevice:moreComing:))]
        fn device_added(&self, _browser: &NSObject, _device: &NSObject, _more: Bool) {}

        #[unsafe(method(deviceBrowser:didRemoveDevice:moreGoing:))]
        fn device_removed(&self, _browser: &NSObject, _device: &NSObject, _more: Bool) {}

        #[unsafe(method(device:didOpenSessionWithError:))]
        fn opened(&self, _device: &NSObject, error: Option<&NSError>) {
            self.events().opened = Some(status(error));
        }

        #[unsafe(method(device:didCloseSessionWithError:))]
        fn closed(&self, _device: &NSObject, _error: Option<&NSError>) {
            self.events().closed = true;
        }

        #[unsafe(method(didRemoveDevice:))]
        fn removed(&self, _device: &NSObject) {
            self.events().removed = true;
        }

        #[unsafe(method(device:didEncounterError:))]
        fn error(&self, _device: &NSObject, error: &NSError) {
            let mut events = self.events();
            events.completed = Some(status(Some(error)));
        }

        #[unsafe(method(scannerDevice:didSelectFunctionalUnit:error:))]
        fn selected(&self, _device: &NSObject, _unit: Option<&NSObject>, error: Option<&NSError>) {
            self.events().selected = Some(status(error));
        }

        #[unsafe(method(scannerDevice:didScanToURL:))]
        fn scan_page(&self, _device: &NSObject, url: &NSURL) {
            if let Some(path) = url.path() {
                self.events().paths.push(PathBuf::from(path.to_string()));
            }
        }

        #[unsafe(method(scannerDevice:didScanToBandData:))]
        fn scan_band(&self, _device: &NSObject, band: &NSObject) {
            let band = super::band::copy(band);
            self.events().bands.push(band);
        }

        #[unsafe(method(scannerDevice:didCompleteScanWithError:))]
        fn scan_complete(&self, _device: &NSObject, error: Option<&NSError>) {
            self.events().completed = Some(status(error));
        }
    }
);

impl Delegate {
    pub(super) fn new(events: Arc<Mutex<Events>>) -> Retained<Self> {
        let initialized = Self::alloc().set_ivars(events);
        // NSObject initializes the allocated subclass with its Rust ivars in place.
        unsafe { msg_send![super(initialized), init] }
    }

    pub(super) fn events(&self) -> std::sync::MutexGuard<'_, Events> {
        self.ivars()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn status(error: Option<&NSError>) -> Result<(), String> {
    match error {
        Some(error) => Err(format!(
            "{} ({})",
            error.localizedDescription(),
            error.code()
        )),
        None => Ok(()),
    }
}
