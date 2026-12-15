use std::time::Duration;

pub(in crate::scanner) const POLL: Duration = Duration::from_millis(25);
pub(in crate::scanner) const STOP_GRACE: Duration = Duration::from_secs(2);
