use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::Page;
use image::RgbaImage;
type PageCallback = Arc<dyn Fn(&Page) + Send + Sync>;

const PREVIEW_INTERVAL: Duration = Duration::from_millis(100);
const PREVIEW_EDGE: u32 = 768;

/// A sampled image together with the native pixel extent it represents.
pub type ScanFrame = (RgbaImage, [u32; 2]);

/// Publishes bounded previews from native transfer callbacks.
#[derive(Clone)]
pub struct ScanPreview {
    pub(crate) duplex_back: Option<super::DuplexBack>,
    publish: Arc<dyn Fn(ScanFrame) + Send + Sync>,
    previous: Arc<Mutex<Option<Instant>>>,
    page: Option<PageCallback>,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    delivered: Arc<std::sync::atomic::AtomicBool>,
}

impl ScanPreview {
    /// Connects the scanner to its preview consumer.
    pub fn new(publish: impl Fn(ScanFrame) + Send + Sync + 'static) -> Self {
        Self {
            duplex_back: None,
            publish: Arc::new(publish),
            previous: Arc::default(),
            page: None,
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            delivered: Arc::default(),
        }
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

    pub(in crate::scanner) fn completed(&self, face: usize, page: &mut Page) {
        // Count physical sides before cleanup or splitting. Each transfer starts at zero.
        if let Some(orientation) = self.duplex_back {
            let side = crate::SheetSide::at(face);
            page.set_sheet_side(side);
            if side == crate::SheetSide::Back {
                orientation.turn(page);
            }
        }
        if let Some(publish) = &self.page {
            publish(page);
        }
    }

    #[cfg(windows)]
    pub(in crate::scanner) fn observes_pages(&self) -> bool {
        self.page.is_some()
    }

    pub(in crate::scanner) fn update(&self, render: impl FnOnce() -> Option<ScanFrame>) {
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
            (self.publish)(image);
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
            (self.publish)(frame);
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
