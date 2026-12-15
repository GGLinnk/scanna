use super::ScanSeries;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub(super) enum Timer {
    Idle,
    Running { started: Instant, delay: Duration },
    Paused(Duration),
}

impl ScanSeries {
    /// Starts the next interval after a successful transfer or an empty feeder poll.
    ///
    /// Manual flatbed sessions and sessions with a pending finish stay idle.
    /// A single step while paused resets the delay without restarting the timer.
    pub fn schedule_next(&mut self, now: Instant) {
        let delay = if self.feeder {
            self.feeder_delay()
        } else {
            Duration::from_secs(self.profile.interval_seconds.into())
        };
        self.timer = if self.finished() || self.finish_requested() || delay.is_zero() {
            Timer::Idle
        } else if self.paused() {
            Timer::Paused(delay)
        } else {
            Timer::Running {
                started: now,
                delay,
            }
        };
    }

    /// Disarms automatic advancement before a transfer, preserving an explicit pause.
    pub fn start_transfer(&mut self) {
        if !self.paused() {
            self.timer = Timer::Idle;
        }
    }

    /// Returns the countdown, including any time frozen by [`Self::pause`].
    ///
    /// A running countdown at zero permits one automatic transfer.
    /// Manual advancement has no countdown.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        match self.timer {
            Timer::Idle => None,
            Timer::Running { started, delay } => {
                Some(delay.saturating_sub(now.saturating_duration_since(started)))
            }
            Timer::Paused(delay) => Some(delay),
        }
    }

    /// Returns whether automatic advancement is suspended.
    pub fn paused(&self) -> bool {
        matches!(self.timer, Timer::Paused(_))
    }

    /// Freezes a running countdown without making the next capture.
    pub fn pause(&mut self, now: Instant) {
        if !self.paused()
            && let Some(delay) = self.remaining(now)
        {
            self.timer = Timer::Paused(delay);
        }
    }

    /// Restarts the countdown with exactly the remaining delay.
    pub fn resume(&mut self, now: Instant) {
        if let Timer::Paused(delay) = self.timer {
            self.timer = Timer::Running {
                started: now,
                delay,
            };
        }
    }
}
