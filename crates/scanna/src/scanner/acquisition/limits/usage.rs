use super::{PageLimits, ScanLimitExceeded, ScanLimits};

#[derive(Clone, Copy)]
pub(in crate::scanner) struct Usage {
    limits: ScanLimits,
    pub(in crate::scanner) page: PageLimits,
    sides: u32,
    retained: u64,
    collect: bool,
}

impl Usage {
    pub(in crate::scanner) fn new(limits: ScanLimits, page: PageLimits, collect: bool) -> Self {
        Self {
            limits,
            page,
            sides: 0,
            retained: 0,
            collect,
        }
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(in crate::scanner) fn policy(self) -> (ScanLimits, PageLimits, bool) {
        (self.limits, self.page, self.collect)
    }

    pub(in crate::scanner) fn remaining(self) -> Result<u64, ScanLimitExceeded> {
        if self.sides >= self.limits.sides.get() {
            return Err(ScanLimitExceeded::Sides(self.limits.sides));
        }
        Ok(self.limits.bytes() - self.retained)
    }

    pub(in crate::scanner) fn check(self, bytes: u64) -> Result<(), ScanLimitExceeded> {
        if bytes > self.remaining()? {
            return Err(ScanLimitExceeded::Decoded(self.limits.mebibytes));
        }
        Ok(())
    }

    pub(in crate::scanner) fn admit(&mut self, bytes: u64) -> Result<(), ScanLimitExceeded> {
        self.check(bytes)?;
        self.sides += 1;
        // An owned stream waits for the consumer before delivering another side.
        if self.collect {
            self.retained += bytes;
        }
        Ok(())
    }
}
