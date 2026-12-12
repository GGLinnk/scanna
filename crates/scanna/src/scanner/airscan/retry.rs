//! Limit polling per page and respect scanner back pressure.

use super::{
    NetworkError,
    defaults::{CANCEL_POLL, INITIAL_DELAY, MAX_DELAY, READY_TIMEOUT},
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime},
};

pub(super) struct PageWait {
    started: Instant,
    delay: Duration,
}

impl PageWait {
    pub(super) fn new() -> Self {
        Self {
            started: Instant::now(),
            delay: INITIAL_DELAY,
        }
    }

    pub(super) fn remaining(&self) -> Result<Duration, NetworkError> {
        READY_TIMEOUT
            .checked_sub(self.started.elapsed())
            .filter(|remaining| !remaining.is_zero())
            .ok_or(NetworkError::ReadyTimeout)
    }

    fn next_delay(
        &mut self,
        header: Option<&str>,
        now: SystemTime,
    ) -> Result<Duration, NetworkError> {
        let delay = header
            .and_then(|value| retry_after(value, now))
            .unwrap_or(self.delay)
            .max(INITIAL_DELAY);
        self.delay = (self.delay * 2).min(MAX_DELAY);
        if delay >= self.remaining()? {
            return Err(NetworkError::ReadyTimeout);
        }
        Ok(delay)
    }

    pub(super) fn pause(
        &mut self,
        header: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<(), NetworkError> {
        let duration = self.next_delay(header, SystemTime::now())?;
        let started = Instant::now();
        while !cancel.load(Ordering::Relaxed) {
            let remaining = duration.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            std::thread::sleep(CANCEL_POLL.min(remaining));
        }
        Ok(())
    }
}

fn retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        // An overflowing decimal delay is longer than any supported scan deadline.
        return Some(Duration::from_secs(value.parse().unwrap_or(u64::MAX)));
    }
    httpdate::parse_http_date(value)
        .ok()
        .map(|date| date.duration_since(now).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_resets_for_each_page_and_honors_both_http_date_and_seconds() {
        let now = SystemTime::UNIX_EPOCH;
        let mut wait = PageWait::new();
        for (header, ms) in [
            (None, 250),
            (Some("bad"), 500),
            (None, 1000),
            (None, 2000),
            (None, 2000),
        ] {
            assert_eq!(wait.next_delay(header, now).unwrap().as_millis(), ms);
        }
        let mut next = PageWait::new();
        assert_eq!(next.next_delay(None, now).unwrap(), INITIAL_DELAY);
        for value in [" 5 ", "Thu, 01 Jan 1970 00:00:05 GMT"] {
            assert_eq!(
                next.next_delay(Some(value), now).unwrap(),
                Duration::from_secs(5)
            );
        }
        assert_eq!(next.next_delay(Some("0"), now).unwrap(), INITIAL_DELAY);
        for value in ["60", "99999999999999999999999"] {
            assert!(matches!(
                next.next_delay(Some(value), now),
                Err(NetworkError::ReadyTimeout)
            ));
        }
    }
}
