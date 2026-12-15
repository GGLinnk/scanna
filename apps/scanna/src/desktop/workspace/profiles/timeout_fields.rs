use scanna::AirScanTimeouts;

/// Holds the draft while a field is empty or has only part of a number.
pub(in crate::desktop) struct TimeoutFields {
    pub headers: String,
    pub page: String,
}

impl From<AirScanTimeouts> for TimeoutFields {
    fn from(limits: AirScanTimeouts) -> Self {
        Self {
            headers: limits.header_seconds.to_string(),
            page: limits.page_seconds.to_string(),
        }
    }
}

impl TimeoutFields {
    pub(in crate::desktop) fn limits(&self) -> Option<AirScanTimeouts> {
        Some(AirScanTimeouts {
            header_seconds: self.headers.trim().parse().ok()?,
            page_seconds: self.page.trim().parse().ok()?,
        })
    }
}
