use std::time::Duration;

pub(super) const READ_LIMIT: u64 = 16 * 1024 * 1024;
pub(super) const TIMEOUT: Duration = Duration::from_secs(60);
pub(super) const POLL: Duration = Duration::from_millis(25);
pub(super) const MAX_LANGUAGE: usize = 96;
pub(super) const COLUMNS: usize = 12;
