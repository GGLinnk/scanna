use std::time::Duration;

pub(super) const COMMAND: &str = "sane-worker";
pub(super) const POLL: Duration = Duration::from_millis(25);
pub(super) const STOP_GRACE: Duration = Duration::from_secs(2);
pub(super) const DEFAULT_IDLE_SECONDS: u64 = 300;
pub(super) const REQUEST_BYTES: u64 = 1024 * 1024;
pub(super) const FRAME: &str = "preview";
pub(super) const OUTCOME: &str = "outcome";
#[cfg(unix)]
pub(super) const DIRECTORY_MODE: u32 = 0o700;
