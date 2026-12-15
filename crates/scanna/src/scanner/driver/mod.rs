//! Bound the caller's wait for synchronous local drivers without unloading live code.

mod call;
pub(super) mod defaults;
#[cfg(test)]
mod tests;
mod timeouts;
mod transfer;

pub use call::stuck_driver_threads;
pub use timeouts::DriverTimeouts;
pub(super) use transfer::acquire;

use super::ScannerError;
use call::Call;
use std::{
    sync::mpsc::RecvTimeoutError,
    time::{Duration, Instant},
};

// Neither a busy SANE session nor a blocked WIA listing can be entered twice.
pub(super) fn exclusive(
    lock: &std::sync::Mutex<()>,
) -> Result<std::sync::MutexGuard<'_, ()>, ScannerError> {
    match lock.try_lock() {
        Ok(guard) => Ok(guard),
        Err(std::sync::TryLockError::WouldBlock) => Err(ScannerError::Busy),
        Err(std::sync::TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
    }
}

pub(super) fn ensure_pending(deadline: Option<Instant>) -> Result<(), ScannerError> {
    if deadline.is_some_and(|end| Instant::now() >= end) {
        return Err(ScannerError::Interrupted);
    }
    Ok(())
}

pub(super) fn query<T: Send + 'static>(
    action: &'static str,
    timeout: Duration,
    operation: impl FnOnce(Option<Instant>) -> Result<T, ScannerError> + Send + 'static,
) -> Result<T, ScannerError> {
    query_with_cleanup(action, timeout, Duration::ZERO, operation)
}

// A private worker can close its device and publish before unloading its driver.
// Its cleanup allowance never extends the deadline passed to the operation.
pub(super) fn query_with_cleanup<T: Send + 'static>(
    action: &'static str,
    timeout: Duration,
    cleanup: Duration,
    operation: impl FnOnce(Option<Instant>) -> Result<T, ScannerError> + Send + 'static,
) -> Result<T, ScannerError> {
    let deadline = if timeout.is_zero() {
        None
    } else {
        Instant::now().checked_add(timeout)
    };
    let call = Call::start(move |_| {
        ensure_pending(deadline)?;
        operation(deadline)
    })?;
    let Some(end) = deadline else {
        return call
            .messages
            .recv()
            .map_err(|_| ScannerError::Interrupted)?;
    };
    match call.messages.recv_timeout(
        end.saturating_duration_since(Instant::now())
            .saturating_add(cleanup),
    ) {
        Ok(result) => result,
        Err(RecvTimeoutError::Disconnected) => Err(ScannerError::Interrupted),
        Err(RecvTimeoutError::Timeout) => Err(call.expired(action)),
    }
}
