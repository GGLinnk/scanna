use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use super::{
    PageLimits, ScanLimits, ScannerError,
    limits::{Tracking, Usage},
};
use crate::{ImportBatch, Page};
use image::RgbaImage;
type PageCallback = Arc<dyn Fn(&Page) + Send + Sync>;

const PREVIEW_INTERVAL: Duration = Duration::from_millis(100);
const PREVIEW_EDGE: u32 = 768;

/// A sampled image together with the native pixel extent it represents.
pub type ScanFrame = (RgbaImage, [u32; 2]);

struct Delivery {
    received: Arc<AtomicUsize>,
    send: Box<dyn Fn(Page) + Send + Sync>,
}

/// Publishes bounded previews from native transfer callbacks.
#[derive(Clone)]
pub struct ScanPreview {
    pub(crate) duplex_back: Option<super::DuplexBack>,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    activity: Option<Arc<dyn Fn() + Send + Sync>>,
    publish: Arc<dyn Fn(ScanFrame) + Send + Sync>,
    previous: Arc<Mutex<Option<Instant>>>,
    page: Option<PageCallback>,
    delivery: Option<Arc<Delivery>>,
    limits: Option<ScanLimits>,
    page_limits: Option<PageLimits>,
    count_streamed: bool,
    pub(in crate::scanner) tracking: Option<Tracking>,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    delivered: Arc<std::sync::atomic::AtomicBool>,
}

impl ScanPreview {
    /// Connects the scanner to its preview consumer.
    pub fn new(publish: impl Fn(ScanFrame) + Send + Sync + 'static) -> Self {
        Self {
            duplex_back: None,
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            activity: None,
            publish: Arc::new(publish),
            previous: Arc::default(),
            page: None,
            delivery: None,
            limits: None,
            page_limits: None,
            count_streamed: false,
            tracking: None,
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            delivered: Arc::default(),
        }
    }

    /// Overrides [ScanLimits::current] for transfers using this preview.
    ///
    /// Reusing a clone starts a fresh count and leaves process settings unchanged.
    /// The same limits apply to input headers and final page delivery.
    #[must_use]
    pub fn with_limits(mut self, limits: ScanLimits) -> Self {
        self.limits = Some(limits);
        self
    }

    /// Overrides [PageLimits::current] for each source stream in this request.
    ///
    /// The override remains independent of [Self::with_limits] and other acquisitions.
    #[must_use]
    pub fn with_page_limits(mut self, limits: PageLimits) -> Self {
        self.page_limits = Some(limits);
        self
    }

    /// Counts all streamed pages together when the consumer keeps them for export.
    ///
    /// By default [crate::scanner::acquire_with_pages] releases each page's decoded
    /// allowance at handoff. The side count always covers the entire acquisition.
    /// Collection and background scans already count all pages.
    #[must_use]
    pub fn count_streamed_pages(mut self) -> Self {
        self.count_streamed = true;
        self
    }

    pub(in crate::scanner) fn begin_transfer(&mut self) {
        let limits = self.limits.unwrap_or_else(ScanLimits::current);
        let collect = self.delivery.is_none() || self.count_streamed;
        let page = self.page_limits.unwrap_or_else(PageLimits::current);
        self.tracking = Some(Tracking::new(limits, page, collect));
    }

    pub(in crate::scanner) fn usage(&self) -> Option<Usage> {
        self.tracking.as_ref().map(Tracking::snapshot)
    }

    pub(in crate::scanner) fn page_limits(&self) -> PageLimits {
        self.usage()
            .map(|usage| usage.page)
            .or(self.page_limits)
            .unwrap_or_else(PageLimits::current)
    }

    pub(in crate::scanner) fn check_size(
        &self,
        size: crate::document::decode::ImageSize,
    ) -> Result<(), ScannerError> {
        use crate::document::decode::ImageSize;
        match size {
            ImageSize::Input(bytes) => self.page_limits().check_input(bytes).map_err(Into::into),
            ImageSize::Decoded { dimensions, bytes } => self.check_raster(dimensions, bytes),
        }
    }

    pub(in crate::scanner) fn check_raster(
        &self,
        dimensions: [u32; 2],
        bytes: u64,
    ) -> Result<(), ScannerError> {
        self.page_limits().check_pixels(dimensions)?;
        self.check_decoded(bytes)
    }

    pub(in crate::scanner) fn check_decoded(&self, bytes: u64) -> Result<(), ScannerError> {
        if let Some(usage) = self.usage() {
            usage.check(bytes)?;
        }
        Ok(())
    }

    pub(in crate::scanner) fn record_decoded(&self, bytes: u64) -> Result<(), ScannerError> {
        if let Some(tracking) = &self.tracking {
            tracking.record(bytes)?;
        }
        Ok(())
    }

    /// Receives each completed physical page before the final batch is returned.
    ///
    /// The callback runs on the transfer thread and should return promptly.
    /// Clone a page to retain its snapshot for an independent preview.
    #[must_use]
    pub fn on_page(mut self, publish: impl Fn(&Page) + Send + Sync + 'static) -> Self {
        self.page = Some(Arc::new(publish));
        self
    }

    pub(super) fn guarded(mut self, scan: super::ScanHandle) -> Self {
        let frames = scan.clone();
        let publish = self.publish;
        self.publish = Arc::new(move |frame| frames.notify(|| publish(frame)));
        if let Some(callback) = self.page.take() {
            self.page = Some(Arc::new(move |page| scan.notify(|| callback(page))));
        }
        self
    }

    pub(crate) fn observe(mut self, observer: impl Fn(&Page) + Send + Sync + 'static) -> Self {
        let previous = self.page.take();
        self.on_page(move |page| {
            observer(page);
            if let Some(callback) = &previous {
                callback(page);
            }
        })
    }

    pub(in crate::scanner) fn into_pages(
        mut self,
        received: Arc<AtomicUsize>,
        send: impl Fn(Page) + Send + Sync + 'static,
    ) -> Self {
        self.delivery = Some(Arc::new(Delivery {
            received,
            send: Box::new(send),
        }));
        self
    }

    pub(in crate::scanner) fn received(&self, batch: &ImportBatch) -> usize {
        self.delivery.as_ref().map_or_else(
            || batch.pages.len(),
            |target| target.received.load(Ordering::Relaxed),
        )
    }

    pub(in crate::scanner) fn accept(
        &self,
        batch: &mut ImportBatch,
        page: Page,
    ) -> Result<(), ScannerError> {
        let face = self.received(batch) + batch.failures.len();
        self.accept_at(batch, page, face, |_| {})
    }

    pub(in crate::scanner) fn accept_at(
        &self,
        batch: &mut ImportBatch,
        mut page: Page,
        face: usize,
        ready: impl FnOnce(&Page),
    ) -> Result<(), ScannerError> {
        self.page_limits()
            .check_pixels(page.uncropped_dimensions())?;
        self.record_decoded(page.decoded_bytes())?;
        self.completed(face, &mut page);
        ready(&page);
        match &self.delivery {
            Some(target) => (target.send)(page),
            None => batch.pages.push(page),
        }
        Ok(())
    }

    fn completed(&self, face: usize, page: &mut Page) {
        // Count physical sides before cleanup or splitting. Each transfer starts at zero.
        if let Some(orientation) = self.duplex_back {
            let side = crate::SheetSide::at(face);
            page.set_sheet_side(side);
            if side == crate::SheetSide::Back {
                orientation.turn(page);
            }
        }
        if let Some(target) = &self.delivery {
            target.received.fetch_add(1, Ordering::Relaxed);
        }
        if let Some(publish) = &self.page {
            publish(page);
        }
    }

    #[cfg(windows)]
    pub(in crate::scanner) fn delivers_pages(&self) -> bool {
        self.delivery.is_some()
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(in crate::scanner) fn on_input(
        mut self,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        self.activity = Some(Arc::new(notify));
        self
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(in crate::scanner) fn note_input(&self) {
        if let Some(notify) = &self.activity {
            notify();
        }
    }

    pub(in crate::scanner) fn publish_frame(&self, frame: ScanFrame) {
        (self.publish)(frame);
    }

    pub(in crate::scanner) fn update(&self, render: impl FnOnce() -> Option<ScanFrame>) {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        self.note_input();
        let mut previous = self
            .previous
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if previous.is_some_and(|time| time.elapsed() < PREVIEW_INTERVAL) {
            return;
        }
        *previous = Some(Instant::now());
        drop(previous);
        if let Some(image) = render() {
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            self.delivered
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.publish_frame(image);
        }
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(in crate::scanner) fn finish_page(&self, image: impl FnOnce() -> Option<ScanFrame>) {
        *self
            .previous
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        if !self
            .delivered
            .swap(false, std::sync::atomic::Ordering::Relaxed)
            && let Some(frame) = image()
        {
            self.publish_frame(frame);
        }
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub(in crate::scanner) fn sample_page(image: &image::DynamicImage) -> ScanFrame {
    let (width, height) = (image.width(), image.height());
    let (w, h) = dimensions(width, height);
    (image.thumbnail_exact(w, h).into_rgba8(), [width, height])
}

pub(in crate::scanner) fn dimensions(width: u32, height: u32) -> (u32, u32) {
    let longest = u64::from(width.max(height).max(PREVIEW_EDGE));
    let scale = |extent| ((u64::from(extent) * u64::from(PREVIEW_EDGE) / longest) as u32).max(1);
    (scale(width), scale(height))
}

pub(in crate::scanner) fn source_coordinate(position: u32, source: u32, preview: u32) -> u32 {
    (u64::from(position) * u64::from(source) / u64::from(preview)) as u32
}
