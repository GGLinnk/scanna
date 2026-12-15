//! Limit polling per page and respect scanner back pressure.

use super::{
    AirScanTimeouts, NetworkError,
    defaults::{CANCEL_POLL, INITIAL_DELAY, MAX_DELAY},
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime},
};

pub(super) struct PageWait {
    limits: AirScanTimeouts,
    started: Instant,
    delay: Duration,
}

impl PageWait {
    pub(super) fn new(limits: AirScanTimeouts) -> Self {
        Self {
            limits,
            started: Instant::now(),
            delay: INITIAL_DELAY,
        }
    }

    // Polling ends at the earlier deadline.
    // Only the page limit applies once the headers arrive.
    pub(super) fn remaining(&self) -> Result<(Duration, Duration), NetworkError> {
        let elapsed = self.started.elapsed();
        self.check_delay(elapsed, Duration::ZERO)?;
        Ok((
            self.limits.headers() - elapsed,
            self.limits.page() - elapsed,
        ))
    }

    fn check_delay(&self, elapsed: Duration, delay: Duration) -> Result<(), NetworkError> {
        let total = elapsed.saturating_add(delay);
        if self.limits.headers() <= self.limits.page() && total >= self.limits.headers() {
            return Err(NetworkError::ReadyTimeout);
        }
        if total >= self.limits.page() {
            return Err(NetworkError::PageTimeout);
        }
        Ok(())
    }

    pub(super) fn check_body(&self) -> Result<(), NetworkError> {
        if self.started.elapsed() >= self.limits.page() {
            return Err(NetworkError::PageTimeout);
        }
        Ok(())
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
        self.check_delay(self.started.elapsed(), delay)?;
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
    fn retries_spend_both_allowances_but_headers_never_limit_the_body() {
        let short = AirScanTimeouts {
            header_seconds: 10_u32.try_into().unwrap(),
            page_seconds: 6_u32.try_into().unwrap(),
        };
        let mut wait = PageWait::new(short);
        wait.started -= Duration::from_secs(4);
        assert!(matches!(
            wait.next_delay(Some("2"), SystemTime::UNIX_EPOCH),
            Err(NetworkError::PageTimeout)
        ));
        assert!(
            PageWait::new(short)
                .next_delay(Some("2"), SystemTime::UNIX_EPOCH)
                .is_ok()
        );
        let mut wait = PageWait::new(AirScanTimeouts::DEFAULT);
        wait.started -= wait.limits.headers();
        assert!(matches!(wait.remaining(), Err(NetworkError::ReadyTimeout)));
        assert!(wait.check_body().is_ok());
        wait.started -= wait.limits.page();
        assert!(matches!(wait.check_body(), Err(NetworkError::PageTimeout)));
    }

    #[test]
    fn backoff_resets_for_each_page_and_honors_both_http_date_and_seconds() {
        let now = SystemTime::UNIX_EPOCH;
        let mut wait = PageWait::new(AirScanTimeouts::DEFAULT);
        for (header, ms) in [
            (None, 250),
            (Some("bad"), 500),
            (None, 1000),
            (None, 2000),
            (None, 2000),
        ] {
            assert_eq!(wait.next_delay(header, now).unwrap().as_millis(), ms);
        }
        let mut next = PageWait::new(AirScanTimeouts::DEFAULT);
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
