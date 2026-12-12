use super::ScanProfile;
use crate::{Page, ScanRequest, Source};
use std::sync::Arc;

/// A flatbed series freezes the frame and device settings until the last capture.
#[derive(Clone, Debug)]
pub struct ScanSeries {
    profile: ScanProfile,
    completed: usize,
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
            identity: Arc::default(),
        })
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
