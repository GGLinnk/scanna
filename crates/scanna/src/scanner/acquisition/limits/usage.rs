use super::{ScanLimitExceeded, ScanLimits};
use crate::Page;

pub(in crate::scanner) struct Usage {
    limits: ScanLimits,
    sides: u32,
    retained: u64,
    collect: bool,
}

impl Usage {
    pub(in crate::scanner) fn new(limits: ScanLimits, collect: bool) -> Self {
        Self {
            limits,
            sides: 0,
            retained: 0,
            collect,
        }
    }

    pub(in crate::scanner) fn admit(&mut self, page: &Page) -> Result<(), ScanLimitExceeded> {
        if self.sides >= self.limits.sides.get() {
            return Err(ScanLimitExceeded::Sides(self.limits.sides));
        }
        let total = self.retained.saturating_add(page.decoded_bytes());
        if total > self.limits.bytes() {
            return Err(ScanLimitExceeded::Decoded(self.limits.mebibytes));
        }
        self.sides += 1;
        // An owned stream waits for the consumer before delivering another side.
        if self.collect {
            self.retained = total;
        }
        Ok(())
    }
}
