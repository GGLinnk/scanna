use std::time::Duration;

pub(in crate::desktop) const VISIBLE_SIDES: usize = 4;

pub(super) const SNAPSHOT_POLL: Duration = Duration::from_millis(100);
