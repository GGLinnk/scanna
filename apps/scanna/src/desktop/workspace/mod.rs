mod actions;
mod editing;
mod profiles;
mod reading;
use editing::Edits;
pub(in crate::desktop) use editing::{Placement, SelectionOrientation};
use profiles::Preferences;
pub(super) use profiles::{
    InvalidPageField, InvalidScanField, Languages, PageFields, ProfileSection, ScanFields,
    TimeoutFields,
};
pub(in crate::desktop) use reading::{Reading, ReadingState};
mod framing;
mod page_copies;
mod peripheral_actions;
mod peripherals;
mod status;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use eframe::egui;

use crate::document::{Document, ExportFormat};

use super::{
    layout, theme,
    worker::{Operation, Worker},
};

pub(super) use peripherals::{GroupDraft, PrintPanel, PrintScope, ScanPanel};
pub(super) use status::Status;

const WORKER_REFRESH: Duration = Duration::from_millis(100);

/// An editable document with native capture, independent tools and background processing.
pub struct Workspace {
    // Keep callbacks alive only as long as this workspace, outside the egui plugin.
    #[cfg(target_os = "linux")]
    reader_context: Option<std::sync::Arc<egui::Context>>,
    pub(super) document: Document,
    pub(super) preview: Option<egui::TextureHandle>,
    pub(super) thumbnails: HashMap<usize, egui::TextureHandle>,
    pub(super) edits: Edits,
    pub(super) preferences: Preferences,
    pub(super) menu: layout::MenuState,
    pub(super) export_format: ExportFormat,
    pub(super) worker: Option<Worker>,
    pub(super) scanner_worker: Option<Worker>,
    pub(super) status: Status,
    pub(super) canvas: layout::CanvasView,
    pub(super) show_scan_preview: bool,
    pub(super) analysis: layout::Analysis,
    pub(super) histogram: layout::HistogramWindow,
    pub(super) files: Vec<layout::FilePicker>,
    pub(super) protection: Option<layout::Protection>,
    pub(super) move_draft: Option<layout::MoveDraft>,
    pub(super) area_draft: Option<layout::AreaDraft>,
    pub(super) last_folder: Option<PathBuf>,
    pub(super) operation_details: Option<Status>,
    pub(super) selected_export: usize,
    pub(super) last_export: Option<Status>,
    pub(super) close_dialog: bool,
    pub(super) scanner: ScanPanel,
    pub(super) printer: PrintPanel,
    allow_close: bool,
    pub(super) dirty: bool,
}

impl Workspace {
    /// Starts a new workspace and queues any files provided on the command line.
    pub fn new(creation: &eframe::CreationContext<'_>, images: Vec<PathBuf>) -> Self {
        Self::with_config(creation, images, None)
    }

    /// Starts a workspace with an optional profile store shared by its read and save operations.
    pub fn with_config(
        creation: &eframe::CreationContext<'_>,
        images: Vec<PathBuf>,
        config: Option<PathBuf>,
    ) -> Self {
        let mut workspace = Self::attached(&creation.egui_ctx);
        workspace.preferences.config = config;
        workspace.load_preferences();
        if crate::scanner::AVAILABLE {
            workspace.refresh_scanners(&creation.egui_ctx);
        }
        if !images.is_empty() {
            workspace.start(Operation::Import(images), &creation.egui_ctx);
        }
        workspace
    }

    /// Starts an isolated sample workspace without driver discovery or saved settings.
    pub fn sample(ctx: &egui::Context) -> Self {
        Self::for_scanner(ctx, scanna::Scanner::sample())
    }

    /// Starts with one selected scanner and no device discovery or stored preferences.
    ///
    /// The workspace loads the scanner's sources asynchronously.
    /// Keep processing frames while [Self::busy] is true.
    /// The operator can still choose another scanner in the main window.
    pub fn for_scanner(ctx: &egui::Context, scanner: scanna::Scanner) -> Self {
        let mut workspace = Self::attached(ctx);
        workspace.preferences.read_only = true;
        workspace.choose_virtual(scanner, ctx);
        workspace
    }

    /// Refreshes the selected scanner's sources without discovering other devices.
    ///
    /// Keeps the last confirmed settings visible while the scanner responds.
    /// Capture stays disabled until the device confirms the mode or you choose another source.
    /// Restoring that mode also restores the active crop area and keeps newer filing and paper edits.
    /// If its previous mode is unavailable, choose a replacement or refresh again.
    /// Returns true when the asynchronous read starts.
    pub fn refresh_sources(&mut self, ctx: &egui::Context) -> bool {
        if self.scanner_busy() || self.series().is_some() {
            return false;
        }
        let Some(device) = self.scanner.selected_device().cloned() else {
            return false;
        };
        self.remember_source();
        self.connect_device(device, ctx);
        self.scanner_worker.is_some()
    }

    /// Sets the initial directory for the next file window.
    pub fn set_file_directory(&mut self, directory: PathBuf) {
        self.last_folder = Some(directory);
    }

    /// Lists the paths committed by the most recent export that saved at least one file.
    ///
    /// The paths follow write order even if a later file or a post-save program failed.
    /// The list is local to this workspace and survives edits to the open pages.
    pub fn saved_files(&self) -> &[PathBuf] {
        self.last_export
            .as_ref()
            .map_or(&[], |report| &report.files)
    }

    /// Returns the most recent JSON output or diagnostic from the page analysis window.
    pub fn analysis_result(&self) -> &str {
        &self.analysis.result
    }

    /// Returns the encoding and automation settings for the next export.
    pub fn export_settings(&self) -> &scanna::ExportSettings {
        &self.scanner.options.export
    }

    /// Returns the current document without exposing mutable UI state.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Indicates whether a document or device operation is still running.
    pub fn busy(&self) -> bool {
        self.scanner_busy()
    }

    /// Returns the current transfer until the workspace consumes its final report.
    ///
    /// A clone can observe physical captures or request a stop from another thread.
    /// Keep processing desktop events until [Self::busy] returns false.
    pub fn active_scan(&self) -> Option<&scanna::ScanHandle> {
        self.scanner.transfer.as_ref()
    }

    /// Returns the physical side currently held in the preview during capture.
    ///
    /// The number counts completed sides before local cropping, splitting or blank removal.
    /// The live view and a finished acquisition both return `None`.
    pub fn reviewed_side(&self) -> Option<scanna::PageNumber> {
        self.worker.as_ref()?.review.selection()
    }

    /// Returns the page count in the open print window before multiplying by copies.
    ///
    /// An invalid range or a missing group returns zero while the window is open.
    pub fn print_page_count(&self) -> Option<usize> {
        self.printer.visible.then(|| self.printer.scope.count(self))
    }

    /// Returns the current print view with the live document and area numbers.
    ///
    /// Closing the window or clearing the requested selection yields no view.
    pub fn print_preview_page(&self) -> Option<scanna::PrintPage<'_>> {
        if !self.printer.visible {
            return None;
        }
        let preview = self.printer.scope.preview(self).ok()?;
        preview.views().get(self.printer.viewer.index).copied()
    }

    /// Indicates whether the print window has decoded the current crop.
    pub fn print_preview_ready(&self) -> bool {
        self.print_preview_page()
            .is_some_and(|view| self.printer.viewer.ready(view.page))
    }

    /// Sets the interval and optional scan count for the next flatbed series.
    ///
    /// A zero interval waits for manual advancement.
    /// Returns false if the source is unavailable, busy or locked by another session.
    pub fn configure_flatbed_series(
        &mut self,
        interval_seconds: u32,
        limit: Option<std::num::NonZeroU32>,
    ) -> bool {
        if self.scanner_busy() || !self.scanner.can_start_series() {
            return false;
        }
        self.scanner.options.interval_seconds = interval_seconds;
        self.scanner.capture_limit = limit.map_or(0, std::num::NonZeroU32::get);
        true
    }

    /// Selects an advertised feeder and configures the next repeated run.
    ///
    /// The limit counts nonempty batches. A zero interval waits one second.
    /// Switching sources resets device settings, the scan area and the sheet limit.
    /// Returns false without changes for an unknown feeder or a busy or active session.
    pub fn configure_feeder_series(
        &mut self,
        source_id: &str,
        interval_seconds: u32,
        limit: Option<std::num::NonZeroU32>,
    ) -> bool {
        if self.scanner_busy()
            || self.series().is_some()
            || self.scanner.selected_device().is_none()
        {
            return false;
        }
        let Some(index) = self
            .scanner
            .sources
            .iter()
            .position(|source| source.feeder && source.id == source_id)
        else {
            return false;
        };
        if Some(index) != self.scanner.source {
            self.select_source(index);
        }
        self.scanner.options.interval_seconds = interval_seconds;
        self.scanner.options.batch.feeder_limit = limit.map_or(0, std::num::NonZeroU32::get);
        true
    }

    /// Returns the orientation used for the next physical back on the current source.
    pub fn duplex_back(&self) -> scanna::DuplexBack {
        self.scanner.back_side
    }

    /// Sets the back-side correction until the source changes.
    ///
    /// The choice stays fixed across repeated batches.
    /// Returns false for a non-duplex source or while a transfer or series is active.
    pub fn set_duplex_back(&mut self, back: scanna::DuplexBack) -> bool {
        if self.scanner_busy() || !self.scanner.can_edit_duplex() {
            return false;
        }
        self.scanner.back_side = back;
        true
    }

    /// Returns whether complete duplex transfers omit blank backs and preserve blank fronts.
    pub fn skips_blank_backs(&self) -> bool {
        self.scanner.skip_blank_backs && !self.scanner.options.cleanup.skip_blank
    }

    pub(in crate::desktop) fn can_skip_blank_backs(&self) -> bool {
        !self.scanner_busy()
            && self.scanner.can_edit_duplex()
            && !self.scanner.options.cleanup.skip_blank
    }

    /// Skips blank backs until the source or profile changes.
    ///
    /// Returns false during a transfer or series, on a non-duplex source or when
    /// cleanup already removes every blank page.
    pub fn set_skip_blank_backs(&mut self, skip: bool) -> bool {
        if !self.can_skip_blank_backs() {
            return false;
        }
        self.scanner.skip_blank_backs = skip;
        true
    }

    /// Returns the active flatbed or feeder session, including its timer and progress.
    pub fn series(&self) -> Option<&scanna::ScanSeries> {
        self.scanner.series.as_ref()
    }

    /// Returns the number of active series pages still in the document.
    pub fn series_pages(&self) -> Option<usize> {
        self.scanner.series_pages()
    }

    // Sample notifications before painting, including transfers started by a shortcut.
    pub(in crate::desktop) fn refresh_scan(&mut self, ctx: &egui::Context) {
        self.scanner.receive_copies();
        if let Some(worker) = &mut self.worker {
            worker.receive_pages(ctx);
            if let Some((image, dimensions)) = worker.take_scan_preview() {
                self.scanner.live_dimensions = dimensions;
                match &mut self.scanner.live_preview {
                    Some(texture) => {
                        texture.set(theme::color_image(&image), egui::TextureOptions::LINEAR)
                    }
                    None => {
                        self.scanner.live_preview = Some(theme::texture(ctx, "live-scan", &image))
                    }
                }
            }
        }
    }

    fn can_close(&mut self, ctx: &egui::Context) -> bool {
        if self.worker.is_some() {
            self.status = Status::message("Wait for the current operation before closing.");
            return false;
        }
        if !self.dirty || self.document.pages().is_empty() {
            return true;
        }
        self.menu = layout::MenuState::default();
        if self.close_dialog {
            layout::focus(ctx, "Close document");
        }
        self.close_dialog = true;
        false
    }

    pub(in crate::desktop) fn request_close(&mut self, ctx: &egui::Context) {
        if self.can_close(ctx) {
            self.close(ctx);
        }
    }

    fn attached(ctx: &egui::Context) -> Self {
        theme::configure(ctx);
        ctx.add_plugin(super::accessibility::Windows::default());
        #[cfg(target_os = "linux")]
        {
            let mut workspace = Self::empty();
            workspace.reader_context = Some(super::accessibility::connect(ctx));
            workspace
        }
        #[cfg(not(target_os = "linux"))]
        Self::empty()
    }

    pub(in crate::desktop) fn empty() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            reader_context: None,
            document: Document::default(),
            preview: None,
            thumbnails: HashMap::new(),
            edits: Edits::default(),
            preferences: Preferences::default(),
            menu: layout::MenuState::default(),
            export_format: ExportFormat::default(),
            worker: None,
            scanner_worker: None,
            status: Status::default(),
            canvas: layout::CanvasView::default(),
            show_scan_preview: true,
            files: Vec::new(),
            analysis: Default::default(),
            histogram: Default::default(),
            protection: None,
            move_draft: None,
            area_draft: None,
            last_folder: None,
            operation_details: None,
            selected_export: 0,
            last_export: None,
            close_dialog: false,
            scanner: ScanPanel::default(),
            printer: PrintPanel::default(),
            allow_close: false,
            dirty: false,
        }
    }
}

impl eframe::App for Workspace {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(worker) = &mut self.scanner_worker {
            if let Some(outcome) = worker.poll() {
                self.scanner_worker = None;
                self.finish_discovery(outcome, ctx);
            } else {
                ctx.request_repaint_after(WORKER_REFRESH);
            }
        }
        if let Some(worker) = &mut self.worker {
            if let Some(outcome) = worker.poll() {
                self.worker = None;
                self.finish(outcome, ctx);
            } else {
                ctx.request_repaint_after(WORKER_REFRESH);
            }
        }
        if self.worker.is_none()
            && !self.close_dialog
            && !self.menu.active()
            && let Some(refresh_at) = self.scanner.refresh_at
        {
            let remaining = refresh_at.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.scanner.refresh_at = None;
                self.run_scan(true, ctx);
            } else {
                ctx.request_repaint_after(remaining);
            }
        }

        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_close
            && !self.can_close(ctx)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if ctx.input(|i| i.focused) {
            if layout::handle_menu(self, ctx) {
                return;
            }
            if self.worker.is_none() && !self.menu.active() {
                self.handle_inputs(ctx);
            }
        } else {
            self.menu = layout::MenuState::default();
        }
        // Give keyboard and pointer commands priority over a timer expiring in the same frame.
        if !self.scanner_busy()
            && !self.close_dialog
            && !self.menu.active()
            && !self.scanner.timer_paused()
            && let Some(remaining) = self.scanner.countdown()
        {
            if remaining.is_zero() {
                if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                    ctx.request_repaint_after(WORKER_REFRESH);
                } else {
                    self.run_scan(false, ctx);
                }
            } else {
                let fraction = Duration::from_nanos(remaining.subsec_nanos().into());
                ctx.request_repaint_after(if fraction.is_zero() {
                    Duration::from_secs(1)
                } else {
                    fraction
                });
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        layout::draw(self, ui);
    }
}
