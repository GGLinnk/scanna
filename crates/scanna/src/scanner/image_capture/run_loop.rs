use std::time::{Duration, Instant};

use crate::scanner::ScannerError;

const TICK: Duration = Duration::from_millis(50);

pub(in crate::scanner) fn tick() {
    if objc2::MainThreadMarker::new().is_some() {
        // Console calls need to deliver delegate messages while waiting for the scanner.
        objc2::rc::autoreleasepool(|_| {
            let deadline =
                objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(TICK.as_secs_f64());
            objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(&deadline);
        });
    } else {
        std::thread::sleep(TICK);
    }
}

pub(super) fn wait<T>(
    timeout: Duration,
    action: &'static str,
    mut ready: impl FnMut() -> Option<T>,
) -> Result<T, ScannerError> {
    let until = Instant::now() + timeout;
    loop {
        if let Some(value) = ready() {
            return Ok(value);
        }
        if Instant::now() >= until {
            return Err(ScannerError::ImageCapture {
                action,
                reason: "The scanner did not respond.".into(),
            });
        }
        tick();
    }
}
