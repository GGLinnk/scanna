//! Keep a process-local reservation until the driver returns.

use super::ScannerError;
use std::{
    collections::HashSet,
    sync::{LazyLock, Mutex},
};

static DEVICES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Holds a device reservation until the driver has returned, including after cancellation.
pub(in crate::scanner) struct Reservation(String);

impl Reservation {
    pub(in crate::scanner) fn claim(id: &str) -> Result<Self, ScannerError> {
        let mut active = DEVICES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !active.insert(id.to_owned()) {
            return Err(ScannerError::Busy);
        }
        Ok(Self(id.to_owned()))
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        DEVICES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reservation_is_per_device_and_released_after_the_worker_returns() {
        let guard = Reservation::claim("scanner A").unwrap();
        assert!(matches!(
            Reservation::claim("scanner A"),
            Err(ScannerError::Busy)
        ));
        assert!(Reservation::claim("scanner B").is_ok());
        drop(guard);
        assert!(Reservation::claim("scanner A").is_ok());
    }
}
