mod actions;
mod framing;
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

use crate::document::{Document, ExportFormat, Page};

use super::{
    layout, theme,
    worker::{Operation, Worker},
};

pub(super) use peripherals::{PrintPanel, ScanPanel};
pub(super) use status::Status;

const WORKER_REFRESH: Duration = Duration::from_millis(100);

pub struct Workspace {
    pub(super) document: Document,
    pub(super) preview: Option<egui::TextureHandle>,
    pub(super) thumbnails: HashMap<PathBuf, egui::TextureHandle>,
    pub(super) removed_page: Option<(usize, Page)>,
    pub(super) export_format: ExportFormat,
    pub(super) worker: Option<Worker>,
    pub(super) scanner_worker: Option<Worker>,
    pub(super) status: Status,
    pub(super) canvas: layout::CanvasView,
    pub(super) show_scan_preview: bool,
    pub(super) show_details: bool,
    pub(super) close_dialog: bool,
    pub(super) scanner: ScanPanel,
    pub(super) printer: PrintPanel,
    allow_close: bool,
    dirty: bool,
}

impl Workspace {
    /// Starts a new workspace and queues any files provided on the command line.
    pub fn new(creation: &eframe::CreationContext<'_>, images: Vec<PathBuf>) -> Self {
        theme::configure(&creation.egui_ctx);
        let mut workspace = Self::empty();
        if crate::scanner::AVAILABLE {
            workspace.refresh_scanners(&creation.egui_ctx);
        }
        if !images.is_empty() {
            workspace.start(Operation::Import(images), &creation.egui_ctx);
        }
        workspace
    }

    pub(in crate::desktop) fn empty() -> Self {
        Self {
            document: Document::default(),
            preview: None,
            thumbnails: HashMap::new(),
            removed_page: None,
            export_format: ExportFormat::default(),
            worker: None,
            scanner_worker: None,
            status: Status::default(),
            canvas: layout::CanvasView::default(),
            show_scan_preview: true,
            show_details: false,
            close_dialog: false,
            scanner: ScanPanel::default(),
            printer: PrintPanel::default(),
            allow_close: false,
            dirty: false,
        }
    }
}

impl eframe::App for Workspace {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(worker) = &self.scanner_worker {
            if let Some(outcome) = worker.poll() {
                self.scanner_worker = None;
                self.finish_discovery(outcome, ctx);
            } else {
                ctx.request_repaint_after(WORKER_REFRESH);
            }
        }
        if let Some(worker) = &self.worker {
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
            if let Some(outcome) = worker.poll() {
                self.worker = None;
                self.finish(outcome, ctx);
            } else {
                ctx.request_repaint_after(WORKER_REFRESH);
            }
        }
        if self.worker.is_none()
            && !self.close_dialog
            && !self.printer.visible
            && !self.show_details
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

        if ctx.input(|input| input.viewport().close_requested()) && !self.allow_close {
            if self.worker.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.status = Status::message("Wait for the current operation before closing.");
            } else if self.dirty && !self.document.pages().is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.printer.visible = false;
                self.close_dialog = true;
            }
        }
        if self.worker.is_none()
            && !self.close_dialog
            && !self.show_details
            && !self.printer.visible
        {
            self.handle_inputs(ctx, frame);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        layout::draw(self, ui, frame);
    }
}
