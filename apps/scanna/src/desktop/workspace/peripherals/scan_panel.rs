use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use eframe::egui;

use crate::{
    desktop::workspace::Status,
    document::{Page, PaperFormat},
    scanner::{ScanRequest, Scanner, Source},
};

const PREVIEW_DPI: i32 = 96;

struct FlatbedSeries {
    request: ScanRequest,
    paper_format: PaperFormat,
    crop: Option<[f32; 4]>,
    completed: usize,
}

pub(in crate::desktop) struct ScanPanel {
    series: Option<FlatbedSeries>,
    pub(in crate::desktop) devices: Vec<Scanner>,
    pub(in crate::desktop) device: usize,
    pub(in crate::desktop) sources: Vec<Source>,
    pub(in crate::desktop) source: usize,
    pub(in crate::desktop) settings: [Option<i32>; 4],
    pub(in crate::desktop) preview: Option<egui::TextureHandle>,
    pub(in crate::desktop) overview_page: Option<Page>,
    pub(in crate::desktop) preview_dimensions: [u32; 2],
    pub(in crate::desktop) preview_dpi: Option<f32>,
    pub(in crate::desktop) live_preview: Option<egui::TextureHandle>,
    pub(in crate::desktop) live_dimensions: [u32; 2],
    pub(in crate::desktop) paper_format: PaperFormat,
    pub(in crate::desktop) crop: [f32; 4],
    pub(in crate::desktop) manual_crop: bool,
    pub(in crate::desktop) refresh_at: Option<Instant>,
    pub(in crate::desktop) status: Status,
    pub(in crate::desktop) cancel: Option<Arc<AtomicBool>>,
}

impl Default for ScanPanel {
    fn default() -> Self {
        Self {
            series: None,
            devices: Vec::new(),
            device: 0,
            sources: Vec::new(),
            source: 0,
            settings: [None; 4],
            preview: None,
            overview_page: None,
            preview_dimensions: [0; 2],
            preview_dpi: None,
            live_preview: None,
            live_dimensions: [0; 2],
            paper_format: PaperFormat::Original,
            crop: [0., 0., 1., 1.],
            manual_crop: false,
            refresh_at: None,
            status: Status::default(),
            cancel: None,
        }
    }
}

impl ScanPanel {
    pub(in crate::desktop) fn can_start_series(&self) -> bool {
        self.series.is_none()
            && self.devices.get(self.device).is_some()
            && self
                .sources
                .get(self.source)
                .is_some_and(|source| !source.feeder)
    }

    pub(in crate::desktop) fn begin_series(&mut self) -> bool {
        if !self.can_start_series() {
            return false;
        }
        let Some(request) = self.request(false) else {
            return false;
        };
        self.series = Some(FlatbedSeries {
            request,
            paper_format: self.paper_format,
            crop: self.manual_crop.then_some(self.crop),
            completed: 0,
        });
        self.refresh_at = None;
        true
    }

    pub(in crate::desktop) fn series_pages(&self) -> Option<usize> {
        self.series.as_ref().map(|series| series.completed)
    }

    pub(in crate::desktop) fn record_series_pages(&mut self, count: usize) {
        if let Some(series) = &mut self.series {
            series.completed += count;
        }
    }

    pub(in crate::desktop) fn end_series(&mut self) -> Option<usize> {
        self.series.take().map(|series| series.completed)
    }

    pub(in crate::desktop) fn capture_framing(&self) -> (PaperFormat, Option<[f32; 4]>) {
        match &self.series {
            Some(series) => (series.paper_format, series.crop),
            None => (self.paper_format, self.manual_crop.then_some(self.crop)),
        }
    }

    pub(in crate::desktop) fn display_dimensions(&self) -> [u32; 2] {
        if self.live_preview.is_some() {
            self.live_dimensions
        } else {
            self.preview_dimensions
        }
    }

    pub(in crate::desktop) fn preview_texture(&self) -> Option<&egui::TextureHandle> {
        self.live_preview.as_ref().or(self.preview.as_ref())
    }

    pub(in crate::desktop) fn clear_overview(&mut self) {
        self.preview = None;
        self.overview_page = None;
        self.preview_dimensions = [0; 2];
        self.preview_dpi = None;
        self.live_preview = None;
        self.refresh_at = None;
        self.manual_crop = false;
        self.crop = [0., 0., 1., 1.];
    }

    pub(in crate::desktop) fn request(&self, preview: bool) -> Option<ScanRequest> {
        if let Some(series) = &self.series {
            return (!preview).then(|| series.request.clone());
        }
        let scanner = self.devices.get(self.device)?;
        let source = self.sources.get(self.source)?;
        if source.feeder && preview {
            return None;
        }
        let controls = [
            &source.resolution,
            &source.color,
            &source.brightness,
            &source.contrast,
        ];
        let [resolution, color, brightness, contrast] = std::array::from_fn(|index| {
            controls[index]
                .as_ref()
                .zip(self.settings[index])
                .map(|(control, value)| control.values.nearest(value))
        });
        let resolution = if preview {
            source
                .resolution
                .as_ref()
                .map(|control| control.values.nearest(PREVIEW_DPI))
        } else {
            resolution
        };
        Some(ScanRequest {
            scanner_id: scanner.id.clone(),
            source_id: source.id.clone(),
            resolution,
            color,
            brightness,
            contrast,
            preview,
        })
    }

    pub(in crate::desktop) fn reset_for_source(&mut self, index: usize) {
        self.source = index;
        self.settings = self
            .sources
            .get(index)
            .map(Source::defaults)
            .unwrap_or_default();
        self.clear_overview();
    }
}
