mod timer;

use super::{CaptureGroup, ScanProfile};
use crate::{GroupName, Page, ScanRequest, Source};
use std::{num::NonZeroU32, sync::Arc, time::Duration};
use timer::Timer;

/// A capture series freezes the frame and device settings until the last capture.
#[derive(Clone, Debug)]
pub struct ScanSeries {
    profile: ScanProfile,
    completed: usize,
    feeder: bool,
    captures: u32,
    limit: Option<NonZeroU32>,
    last_capture: Option<u32>,
    timer: Timer,
    identity: Arc<()>,
}

impl ScanSeries {
    /// Starts an open-ended series on a flatbed with a matching capture profile.
    pub fn begin(source: &Source, profile: ScanProfile) -> Option<Self> {
        Self::begin_flatbed(source, profile, None)
    }

    /// Starts a flatbed series with an optional number of physical scans.
    ///
    /// Each scan can produce several pages or no retained pages.
    /// The limit applies only to this series and leaves the saved profile unchanged.
    /// Previews, invalid settings and mismatched sources return no series.
    pub fn begin_flatbed(
        source: &Source,
        profile: ScanProfile,
        limit: Option<NonZeroU32>,
    ) -> Option<Self> {
        if source.feeder {
            return None;
        }
        Self::start(source, profile, limit)
    }

    /// Starts a repeated feeder session with a fixed source and processing profile.
    ///
    /// The caller can poll again after an empty tray without recording a completed batch.
    pub fn begin_feeder(source: &Source, profile: ScanProfile) -> Option<Self> {
        if !source.feeder {
            return None;
        }
        let limit = NonZeroU32::new(profile.batch.feeder_limit);
        Self::start(source, profile, limit)
    }

    fn start(source: &Source, profile: ScanProfile, limit: Option<NonZeroU32>) -> Option<Self> {
        let request = profile.request.as_ref()?;
        if source.id != request.source_id
            || (request.feeder_duplex.is_some()
                && request.feeder_duplex != source.feeder.then_some(source.duplex))
            || !profile.valid()
        {
            return None;
        }
        Some(Self {
            profile,
            completed: 0,
            feeder: source.feeder,
            captures: 0,
            limit,
            last_capture: None,
            timer: Timer::Idle,
            identity: Arc::default(),
        })
    }

    /// Returns the feeder batch count or no count for a flatbed series.
    pub fn batches(&self) -> Option<u32> {
        self.feeder.then_some(self.captures)
    }

    /// Returns the completed flatbed scans or nonempty feeder batches.
    pub fn captures(&self) -> u32 {
        self.captures
    }

    /// Returns the requested number of physical scans or batches, if bounded.
    pub fn capture_limit(&self) -> Option<NonZeroU32> {
        self.limit
    }

    /// Makes the active scan or batch the last transfer without canceling it.
    ///
    /// Call while receiving sides. Process and file a successful result as usual.
    /// On an empty feeder poll, end the series without calling [Self::finish_capture].
    /// On interruption, keep completed sides and follow the normal recovery path.
    /// Repeating the request leaves the original stop point and capture limit intact.
    pub fn finish_after_current(&mut self) {
        self.last_capture
            .get_or_insert_with(|| self.captures.saturating_add(1));
        self.timer = Timer::Idle;
    }

    /// Returns whether the caller asked to finish after the active transfer.
    ///
    /// When true, do not start another transfer, even if the feeder was empty.
    pub fn finish_requested(&self) -> bool {
        self.last_capture.is_some()
    }

    fn finished(&self) -> bool {
        self.limit.is_some_and(|limit| self.captures >= limit.get())
            || self.last_capture.is_some_and(|last| self.captures >= last)
    }

    /// Records a completed feeder batch and returns whether another one is due.
    ///
    /// A zero limit allows the caller to continue until canceled.
    pub fn finish_batch(&mut self) -> bool {
        self.feeder && self.finish_capture()
    }

    /// Records one successful flatbed scan or nonempty feeder batch.
    ///
    /// Returns whether another acquisition is allowed.
    /// Call [`Self::record`] or [`Self::recount`] separately for logical output pages.
    /// An empty feeder poll must only call [`Self::schedule_next`].
    #[must_use]
    pub fn finish_capture(&mut self) -> bool {
        if !self.finished() {
            self.captures = self.captures.saturating_add(1);
        }
        if self.finished() {
            self.timer = Timer::Idle;
            return false;
        }
        true
    }

    /// Returns the polling delay, including a short pause when no interval is configured.
    pub fn feeder_delay(&self) -> Duration {
        Duration::from_secs(u64::from(self.profile.interval_seconds.max(1)))
    }

    /// Returns the same settings for each manual or timed acquisition.
    pub fn request(&self) -> Option<ScanRequest> {
        self.profile.request.clone()
    }

    /// Returns the assigned name for subsequent captures, including every side and region.
    ///
    /// Use [ScanProfile::capture_group] on [Self::profile] to distinguish preserving and clearing.
    pub fn group(&self) -> Option<GroupName<'_>> {
        GroupName::new(&self.profile.group)
    }

    /// Changes the group for future scans in this series only.
    ///
    /// Call between transfers before framing the next pages with [Self::profile].
    /// Passing `None` clears incoming names even if the source already has groups.
    /// Existing pages, the saved profile, capture settings and timer are unaffected.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{GroupName, ScanProfile, ScanSeries, Scanner, scanner};
    ///
    /// let device = Scanner::sample();
    /// let source = &scanner::sources(&device)?[0];
    /// let profile = ScanProfile {
    ///     request: source.request(&device, source.defaults(), false),
    ///     group: "Orders".into(),
    ///     ..Default::default()
    /// };
    /// let mut series = ScanSeries::begin(source, profile.clone()).unwrap();
    /// series.set_group(GroupName::new("Receipts"));
    /// assert_eq!(series.profile().group, "Receipts");
    /// assert_eq!(profile.group, "Orders");
    /// series.set_group(None);
    /// assert!(series.group().is_none());
    /// # Ok::<(), scanna::ScannerError>(())
    /// ```
    pub fn set_group(&mut self, group: Option<GroupName<'_>>) {
        self.set_capture_group(group.map_or(CaptureGroup::Ungrouped, CaptureGroup::Named));
    }

    /// Applies a grouping choice to subsequent scans without changing the saved profile or timer.
    ///
    /// Use [CaptureGroup::FromSource] to restore the file's individual names.
    pub fn set_capture_group(&mut self, choice: CaptureGroup<'_>) {
        self.profile.set_capture_group(choice);
    }

    /// Returns the fixed acquisition and processing settings with the current group.
    pub fn profile(&self) -> &ScanProfile {
        &self.profile
    }

    /// Associates pages with this series before processing and editing.
    ///
    /// The association survives splits, undo and cleanup, independently of user groups.
    pub fn tag(&self, pages: &mut [Page]) {
        for page in pages {
            page.set_series(&self.identity);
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

    /// Recounts this series in the current document after edits or undo.
    ///
    /// Pass all document pages, including pages from earlier sessions.
    /// Only pages tagged with [`Self::tag`] count toward the total.
    /// This leaves the capture limit, timer and physical scan count unchanged.
    pub fn recount(&mut self, pages: &[Page]) {
        self.completed = pages
            .iter()
            .filter(|page| self.contains(page))
            .map(|page| page.output_views().len())
            .sum();
    }

    /// Returns the number of retained output pages.
    pub fn completed(&self) -> usize {
        self.completed
    }
}
