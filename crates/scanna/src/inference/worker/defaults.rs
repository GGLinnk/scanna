use std::time::Duration;

pub(super) const COMMAND: &str = "__scanna-model-v1";
pub(super) const TIMEOUT: Duration = Duration::from_secs(120);
pub(super) const POLL: Duration = Duration::from_millis(20);
pub(super) const HEADER_BYTES: usize = 64 * 1024;
pub(super) const IMAGE_BYTES: u64 = 512 * 1024 * 1024;
pub(super) const REPLY_BYTES: u64 = 8 * 1024 * 1024;
