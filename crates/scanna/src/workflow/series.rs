use super::ScanProfile;
use crate::{Page, ScanRequest, Source};
use std::sync::Arc;

/// A capture series freezes the frame and device settings until the last capture.
#[derive(Clone, Debug)]
pub struct ScanSeries {
    profile: ScanProfile,
    completed: usize,
    batches: Option<u32>,
    identity: Arc<()>,
}

impl ScanSeries {
    /// Rejects previews, missing requests and feeder sources.
    pub fn begin(source: &Source, profile: ScanProfile) -> Option<Self> {
        let request = profile.request.as_ref()?;
        if source.feeder || source.id != request.source_id || !profile.valid() {
            return None;
        }
        Some(Self {
            profile,
            completed: 0,
            batches: None,
            identity: Arc::default(),
        })
    }

    /// Starts a repeated feeder session with a fixed source and processing profile.
    ///
    /// The caller can poll again after an empty tray without recording a completed batch.
    pub fn begin_feeder(source: &Source, profile: ScanProfile) -> Option<Self> {
        let request = profile.request.as_ref()?;
        if !source.feeder || source.id != request.source_id || !profile.valid() {
            return None;
        }
        Some(Self {
            profile,
            completed: 0,
            batches: Some(0),
            identity: Arc::default(),
        })
    }

    /// Returns the feeder batch count or no count for a flatbed series.
    pub fn batches(&self) -> Option<u32> {
        self.batches
    }

    /// Records a completed feeder batch and returns whether another one is due.
    ///
    /// A zero limit allows the caller to continue until canceled.
    pub fn finish_batch(&mut self) -> bool {
        let Some(count) = &mut self.batches else {
            return false;
        };
        *count = count.saturating_add(1);
        let limit = self.profile.batch.feeder_limit;
        limit == 0 || *count < limit
    }

    /// Returns the polling delay, including a short pause when no interval is configured.
    pub fn feeder_delay(&self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.profile.interval_seconds.max(1)))
    }

    /// Returns the same settings for each manual or timed acquisition.
    pub fn request(&self) -> Option<ScanRequest> {
        self.profile.request.clone()
    }

    /// Returns the locked processing and output preferences.
    pub fn profile(&self) -> &ScanProfile {
        &self.profile
    }

    /// Associates pages with this series before processing and editing.
    ///
    /// The association survives splits, undo and cleanup, independently of user groups.
    pub fn tag(&self, pages: &mut [Page]) {
        for page in pages {
            page.series = Some(Arc::clone(&self.identity));
        }
    }

    /// Tests membership so that an automatic save can follow the final document order.
    pub fn contains(&self, page: &Page) -> bool {
        page.series
            .as_ref()
            .is_some_and(|id| Arc::ptr_eq(id, &self.identity))
    }

    /// Records finished logical pages only.
    pub fn record(&mut self, added: usize) {
        self.completed = self.completed.saturating_add(added);
    }

    /// Returns the number of retained output pages.
    pub fn completed(&self) -> usize {
        self.completed
    }
}
