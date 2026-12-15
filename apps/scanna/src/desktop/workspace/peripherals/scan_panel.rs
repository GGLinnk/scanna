mod retained;

use std::time::{Duration, Instant};

use eframe::egui;

use crate::{
    desktop::workspace::Status,
    document::{Page, PaperFormat},
    scanner::{ScanRequest, Scanner, Source},
};

use super::GroupDraft;
use scanna::{ScanProfile, ScanSeries};

pub(in crate::desktop) struct ScanPanel {
    pub(in crate::desktop::workspace) series: Option<ScanSeries>,
    pub(in crate::desktop) group_draft: Option<GroupDraft>,
    pub(in crate::desktop) options: ScanProfile,
    pub(in crate::desktop::workspace) copies: Option<super::super::page_copies::CopySession>,
    pub(in crate::desktop) region: usize,
    pub(in crate::desktop) capture_limit: u32,
    pub(in crate::desktop) back_side: scanna::DuplexBack,
    pub(in crate::desktop) skip_blank_backs: bool,
    pub(in crate::desktop) devices: Vec<Scanner>,
    pub(in crate::desktop) device: Option<usize>,
    pub(in crate::desktop::workspace) missing: Option<String>,
    retained: Option<retained::RetainedSource>,
    pub(in crate::desktop) sources: Vec<Source>,
    pub(in crate::desktop) source: Option<usize>,
    pub(in crate::desktop) area: Option<scanna::ScanArea>,
    pub(in crate::desktop) fixed_dimensions: Option<[f32; 2]>,
    pub(in crate::desktop) page_limit: u32,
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
    pub(in crate::desktop) transfer: Option<scanna::ScanHandle>,
}

impl Default for ScanPanel {
    fn default() -> Self {
        Self {
            series: None,
            group_draft: None,
            options: ScanProfile::default(),
            copies: None,
            region: 0,
            capture_limit: 0,
            back_side: scanna::DuplexBack::default(),
            skip_blank_backs: false,
            devices: Vec::new(),
            device: None,
            missing: None,
            retained: None,
            sources: Vec::new(),
            source: None,
            area: None,
            fixed_dimensions: None,
            page_limit: 0,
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
            transfer: None,
        }
    }
}

impl ScanPanel {
    pub(in crate::desktop) fn selected_device(&self) -> Option<&Scanner> {
        self.devices.get(self.device?)
    }

    pub(in crate::desktop) fn select_device(&mut self, device: Scanner) {
        let index = self
            .devices
            .iter()
            .position(|known| known.id == device.id)
            .unwrap_or_else(|| {
                self.devices.push(device);
                self.devices.len() - 1
            });
        self.device = Some(index);
        self.missing = None;
    }

    pub(in crate::desktop::workspace) fn disconnect(&mut self, id: String) {
        self.missing = Some(id);
        self.device = None;
        self.unload_sources();
    }

    pub(in crate::desktop::workspace) fn unload_sources(&mut self) {
        self.sources.clear();
        self.source = None;
        self.clear_overview();
    }

    pub(in crate::desktop) fn selected_source(&self) -> Option<&Source> {
        self.sources.get(self.source?)
    }

    pub(in crate::desktop) fn needs_source_choice(&self) -> bool {
        !self.sources.is_empty() && self.selected_source().is_none()
    }

    pub(in crate::desktop) fn can_start_series(&self) -> bool {
        self.series.is_none()
            && self.selected_device().is_some()
            && self.selected_source().is_some_and(|source| !source.feeder)
    }

    pub(in crate::desktop) fn can_repeat_feeder(&self) -> bool {
        self.series.is_none()
            && self.selected_device().is_some()
            && self.selected_source().is_some_and(|s| s.feeder)
    }

    pub(in crate::desktop) fn can_edit_duplex(&self) -> bool {
        self.can_repeat_feeder() && self.selected_source().is_some_and(|source| source.duplex)
    }

    pub(in crate::desktop) fn toggle_backs(&mut self) {
        use scanna::DuplexBack::{AsScanned, Rotate180};
        if self.can_edit_duplex() {
            self.back_side = match self.back_side {
                AsScanned => Rotate180,
                Rotate180 => AsScanned,
            };
        }
    }

    pub(in crate::desktop) fn feeder_batches(&self) -> Option<u32> {
        self.series.as_ref().and_then(ScanSeries::batches)
    }

    pub(in crate::desktop::workspace) fn schedule_next(&mut self, ctx: &egui::Context) {
        if let Some(session) = &mut self.series {
            session.schedule_next(Instant::now());
            ctx.request_repaint();
        }
    }

    /// A retry must never restart an unattended series without an explicit resume.
    pub(in crate::desktop::workspace) fn pause_after_failure(&mut self) {
        if let Some(session) = &mut self.series {
            let now = Instant::now();
            session.schedule_next(now);
            session.pause(now);
        }
    }

    pub(in crate::desktop) fn countdown(&self) -> Option<Duration> {
        self.series.as_ref()?.remaining(Instant::now())
    }

    pub(in crate::desktop) fn timer_paused(&self) -> bool {
        self.series.as_ref().is_some_and(ScanSeries::paused)
    }

    pub(in crate::desktop) fn file_source(&self) -> bool {
        self.selected_device().is_some_and(Scanner::is_file)
    }

    pub(in crate::desktop) fn begin_group_edit(&mut self) {
        let file = self.file_source();
        if let Some(session) = &mut self.series {
            session.pause(Instant::now());
            self.group_draft
                .get_or_insert_with(|| GroupDraft::new(session.profile(), file));
        }
    }

    pub(in crate::desktop) fn apply_group_edit(&mut self, draft: &GroupDraft) {
        if let Some(session) = &mut self.series {
            session.set_capture_group(draft.choice());
        }
    }

    pub(in crate::desktop) fn toggle_timer(&mut self, ctx: &egui::Context) {
        if self.group_draft.is_some() {
            return;
        }
        if let Some(session) = &mut self.series {
            let now = Instant::now();
            if session.paused() {
                session.resume(now);
            } else {
                session.pause(now);
            }
            ctx.request_repaint();
        }
    }

    pub(in crate::desktop) fn begin_series(&mut self) -> bool {
        if !self.can_start_series() {
            return false;
        }
        self.series = self.selected_source().and_then(|source| {
            ScanSeries::begin_flatbed(
                source,
                self.profile(),
                std::num::NonZeroU32::new(self.capture_limit),
            )
        });
        self.refresh_at = None;
        self.series.is_some()
    }

    pub(in crate::desktop) fn begin_feeder(&mut self) -> bool {
        if !self.can_repeat_feeder() {
            return false;
        }
        self.series = self
            .selected_source()
            .and_then(|source| ScanSeries::begin_feeder(source, self.profile()));
        self.refresh_at = None;
        self.series.is_some()
    }

    pub(in crate::desktop) fn series_pages(&self) -> Option<usize> {
        self.series.as_ref().map(ScanSeries::completed)
    }

    pub(in crate::desktop::workspace) fn take_series(&mut self) -> Option<ScanSeries> {
        self.group_draft = None;
        self.copies = None;
        self.series.take()
    }

    pub(in crate::desktop) fn end_series(&mut self) -> Option<usize> {
        self.take_series().map(|series| series.completed())
    }

    pub(in crate::desktop) fn profile(&self) -> ScanProfile {
        if let Some(series) = &self.series {
            return series.profile().clone();
        }
        let mut profile = self.options.clone();
        profile.request = self.request(false);
        profile.paper = self.paper_format;
        if profile.regions.is_empty() && self.manual_crop {
            profile.regions.push(self.crop);
        }
        profile
    }

    pub(in crate::desktop) fn use_regions(&mut self, regions: Vec<[f32; 4]>, active: usize) {
        self.region = active.min(regions.len().saturating_sub(1));
        self.options.regions = regions;
        if let Some(&crop) = self.options.regions.get(self.region) {
            self.crop = crop;
            self.manual_crop = true;
        } else {
            self.manual_crop = false;
            self.frame_overview();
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
        self.options.regions.clear();
        self.region = 0;
        self.crop = [0., 0., 1., 1.];
    }

    pub(in crate::desktop) fn request(&self, preview: bool) -> Option<ScanRequest> {
        if let Some(series) = &self.series {
            return if preview { None } else { series.request() };
        }
        let mut request =
            self.selected_source()?
                .request(self.selected_device()?, self.settings, preview)?;
        request.area = self.area;
        request.page_limit = (self.page_limit > 0).then_some(self.page_limit);
        Some(request)
    }

    pub(in crate::desktop) fn reset_for_source(&mut self, index: usize) {
        self.forget_source();
        self.source = self.sources.get(index).map(|_| index);
        self.area = None;
        self.fixed_dimensions = None;
        self.page_limit = 0;
        self.back_side = scanna::DuplexBack::default();
        self.skip_blank_backs = false;
        self.settings = self
            .sources
            .get(index)
            .map(Source::defaults)
            .unwrap_or_default();
        self.clear_overview();
    }
}
