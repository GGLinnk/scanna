pub(super) use crate::scanner::driver::defaults::{POLL, STOP_GRACE};

pub(super) const COMMAND: &str = "sane-worker";
pub(super) const ACCEPTED: u8 = b'A';
pub(super) const REQUEST_BYTES: u64 = 1024 * 1024;
pub(super) const INPUT: &str = "input";
pub(super) const FRAME: &str = "preview";
pub(super) const OUTCOME: &str = "outcome";
pub(super) const QUERY_REPLY: &str = "reply";
#[cfg(unix)]
pub(super) const DIRECTORY_MODE: u32 = 0o700;
