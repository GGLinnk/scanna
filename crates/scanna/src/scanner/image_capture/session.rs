use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use objc2::{msg_send, rc::Retained, runtime::Bool};
use objc2_foundation::{NSArray, NSNumber, NSObject, NSString, NSURL};

use crate::scanner::ScannerError;

use super::{
    delegate::{Delegate, Events},
    main_thread::{self, MainObject},
    run_loop,
    transfer::Transfer,
};

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(20);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);
const TRANSFER_IDLE_TIMEOUT: Duration = Duration::from_secs(300);
const FILE_BASED_TRANSFER: usize = 0;
const MEMORY_BASED_TRANSFER: usize = 1;
const MAX_BAND_BYTES: u32 = 256 * 1024;

pub(super) struct Session {
    device: MainObject,
    _delegate: MainObject,
    events: Arc<Mutex<Events>>,
}

impl Session {
    pub(super) fn open(device: MainObject) -> Result<Self, ScannerError> {
        let events = Arc::new(Mutex::new(Events::default()));
        let delegate =
            main_thread::run(|| MainObject::retain(Delegate::new(events.clone()).into_super()));
        let session = Self {
            device,
            _delegate: delegate,
            events,
        };
        session
            .device
            .with_pair(&session._delegate, |device, delegate| {
                // Install the delegate before opening the device, on the same main-queue turn.
                unsafe {
                    let _: () = msg_send![device, setDelegate: delegate];
                    let _: () = msg_send![device, requestOpenSession];
                }
            });
        let status = run_loop::wait(CONNECTION_TIMEOUT, "open a scanner session", || {
            let mut events = session.events();
            if events.removed {
                return Some(Err("The scanner disconnected.".into()));
            }
            events.opened.take()
        })?;
        status.map_err(|reason| ScannerError::ImageCapture {
            action: "open a scanner session",
            reason,
        })?;
        Ok(session)
    }

    pub(super) fn source_types(&self) -> Result<Vec<usize>, ScannerError> {
        run_loop::wait(CONNECTION_TIMEOUT, "read the scanner sources", || {
            self.device.with(|device| {
                // The device returns NSNumber values representing its functional unit types.
                let types: Option<Retained<NSArray<NSNumber>>> =
                    unsafe { msg_send![device, availableFunctionalUnitTypes] };
                types.filter(|types| !types.is_empty()).map(|types| {
                    types
                        .to_vec()
                        .iter()
                        .map(|kind| kind.unsignedIntegerValue())
                        .collect()
                })
            })
        })
    }

    pub(super) fn select(&self, kind: usize) -> Result<MainObject, ScannerError> {
        let current = self.device.with(|device| {
            // selectedFunctionalUnit is valid while the scan session stays open.
            let current: Option<Retained<NSObject>> =
                unsafe { msg_send![device, selectedFunctionalUnit] };
            current.and_then(|selected| {
                let actual: usize = unsafe { msg_send![&selected, type] };
                (actual == kind).then(|| MainObject::retain(selected))
            })
        });
        if let Some(current) = current {
            return Ok(current);
        }
        self.events().selected = None;
        self.device.with(|device| unsafe {
            let _: () = msg_send![device, requestSelectFunctionalUnit: kind];
        });
        let status = run_loop::wait(CONNECTION_TIMEOUT, "select the scan source", || {
            self.events().selected.take()
        })?;
        status.map_err(|reason| ScannerError::ImageCapture {
            action: "select the scan source",
            reason,
        })?;
        self.device.with(|device| {
            let unit: Option<Retained<NSObject>> =
                unsafe { msg_send![device, selectedFunctionalUnit] };
            unit.map(MainObject::retain)
                .ok_or(ScannerError::SourceMissing)
        })
    }

    pub(super) fn scan(
        &self,
        transfer: &mut Transfer<'_>,
        cancel: &AtomicBool,
    ) -> Option<ScannerError> {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let directory = transfer.directory;
        let use_bands = transfer.use_bands;
        self.device.with(|device| {
            let directory =
                NSURL::fileURLWithPath(&NSString::from_str(&directory.to_string_lossy()));
            // Memory transfers deliver incremental pixels through didScanToBandData.
            unsafe {
                let _: () = msg_send![device, setDownloadsDirectory: &*directory];
                if use_bands {
                    let _: () = msg_send![device, setTransferMode: MEMORY_BASED_TRANSFER];
                    let _: () = msg_send![device, setMaxMemoryBandSize: MAX_BAND_BYTES];
                } else {
                    let _: () = msg_send![device, setTransferMode: FILE_BASED_TRANSFER];
                }
                let _: () = msg_send![device, setDocumentName: &*NSString::from_str("Scan")];
                let _: () = msg_send![device, setDocumentUTI: &*NSString::from_str("public.tiff")];
                let _: () = msg_send![device, requestScan];
            }
        });
        let mut last_update = Instant::now();
        let mut cancel_started = None;
        loop {
            let (bands, paths, removed, completed) = {
                let mut events = self.events();
                (
                    std::mem::take(&mut events.bands),
                    std::mem::take(&mut events.paths),
                    events.removed,
                    events.completed.take(),
                )
            };
            if !bands.is_empty() || !paths.is_empty() {
                if let Err(error) = transfer.receive(bands, paths) {
                    self.cancel_scan();
                    return Some(error);
                }
                last_update = Instant::now();
            }
            if removed {
                return Some(ScannerError::ImageCapture {
                    action: "complete the scan",
                    reason: "The scanner disconnected.".into(),
                });
            }
            if let Some(status) = completed {
                return status
                    .err()
                    .filter(|_| {
                        !cancel.load(Ordering::Relaxed)
                            && !(cancel_started.is_some() && transfer.at_limit())
                    })
                    .map(|reason| ScannerError::ImageCapture {
                        action: "complete the scan",
                        reason,
                    });
            }
            if (cancel.load(Ordering::Relaxed) || transfer.at_limit()) && cancel_started.is_none() {
                self.cancel_scan();
                cancel_started = Some(Instant::now());
            }
            if cancel_started.is_some_and(|start| start.elapsed() >= CLOSE_TIMEOUT) {
                return None;
            }
            if last_update.elapsed() >= TRANSFER_IDLE_TIMEOUT {
                self.cancel_scan();
                return Some(ScannerError::ImageCapture {
                    action: "complete the scan",
                    reason: "The scanner stopped responding.".into(),
                });
            }
            run_loop::tick();
        }
    }

    fn cancel_scan(&self) {
        self.device.with(|device| unsafe {
            let _: () = msg_send![device, cancelScan];
        });
    }

    pub(super) fn events(&self) -> std::sync::MutexGuard<'_, Events> {
        self.events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.device.with(|device| unsafe {
            let open: Bool = msg_send![device, hasOpenSession];
            if open.as_bool() {
                let _: () = msg_send![device, requestCloseSession];
            }
        });
        let _ = run_loop::wait(CLOSE_TIMEOUT, "close the scanner session", || {
            (self.events().closed || self.events().removed).then_some(())
        });
        self.device.with(|device| unsafe {
            let _: () = msg_send![device, setDelegate: Option::<&NSObject>::None];
        });
    }
}
