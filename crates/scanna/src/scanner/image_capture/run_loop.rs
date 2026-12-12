use std::time::{Duration, Instant};

use crate::scanner::ScannerError;

const TICK: Duration = Duration::from_millis(50);

pub(super) fn tick() {
    std::thread::sleep(TICK);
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
