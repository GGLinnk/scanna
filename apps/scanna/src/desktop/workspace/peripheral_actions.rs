use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use eframe::egui;

use crate::{
    printer::{self, PrintRequest, Printer, PrinterError},
    scanner::{self, Acquisition, Scanner, ScannerError, Source},
};

use super::{Operation, Status, Worker, Workspace, status::describe_error, theme};
use crate::desktop::worker::Outcome;

const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(450);

impl Workspace {
    pub(in crate::desktop) fn scanner_busy(&self) -> bool {
        self.worker.is_some() || self.scanner_worker.is_some()
    }

    pub(super) fn start_discovery(&mut self, operation: Operation, ctx: &egui::Context) {
        self.scanner.status = Status::default();
        match Worker::start(operation, ctx) {
            Ok(worker) => self.scanner_worker = Some(worker),
            Err(error) => {
                self.scanner.status = Status::failure("Could not start scanner discovery.", &error)
            }
        }
    }

    pub(super) fn finish_discovery(&mut self, outcome: Outcome, ctx: &egui::Context) {
        if matches!(outcome, Outcome::Interrupted) {
            self.scanner.status =
                Status::message("Scanner discovery stopped. Refresh to try again.");
        } else {
            self.finish(outcome, ctx);
        }
    }

    pub(in crate::desktop) fn refresh_scanners(&mut self, ctx: &egui::Context) {
        if !scanner::AVAILABLE
            || self.scanner_worker.is_some()
            || self.scanner.cancel.is_some()
            || self.scanner.series_pages().is_some()
        {
            return;
        }
        self.scanner.sources.clear();
        self.scanner.clear_overview();
        self.start_discovery(Operation::DiscoverScanners, ctx);
    }

    pub(in crate::desktop) fn choose_scanner(&mut self, index: usize, ctx: &egui::Context) {
        if self.scanner.series_pages().is_some() {
            return;
        }
        self.scanner.device = index;
        self.scanner.sources.clear();
        self.scanner.clear_overview();
        if let Some(scanner) = self.scanner.devices.get(index).cloned() {
            self.start_discovery(Operation::ReadScanSources(scanner), ctx);
        }
    }

    pub(in crate::desktop) fn select_source(&mut self, index: usize) {
        if self.scanner.series_pages().is_some() {
            return;
        }
        self.scanner.reset_for_source(index);
        self.show_scanner_preview(true);
        self.canvas.reset();
    }

    pub(in crate::desktop) fn scan_settings_changed(&mut self) {
        if self.scanner.series_pages().is_none()
            && self.scanner.preview.is_some()
            && self.scanner.request(true).is_some()
        {
            self.scanner.refresh_at = Some(Instant::now() + PREVIEW_DEBOUNCE);
        }
    }

    pub(in crate::desktop) fn start_series(&mut self, ctx: &egui::Context) {
        self.scanner.options.format = self.export_format;
        if !self.scanner.profile().valid() {
            self.status = Status::message(
                "Check the output folder, template and scan settings before starting a series.",
            );
            return;
        }
        self.edits.placement = super::Placement::Append;
        if !self.scanner_busy() && (self.scanner.begin_series() || self.scanner.begin_feeder()) {
            self.run_scan(false, ctx);
            if self.worker.is_none() {
                let _ = self.scanner.end_series();
            }
        }
    }

    pub(in crate::desktop) fn finish_series(&mut self) {
        if self.scanner.cancel.is_none()
            && let Some(count) = self.scanner.end_series()
        {
            let noun = if count == 1 { "page" } else { "pages" };
            self.status = Status::success(format!("Series finished. Scanned {count} {noun}."));
        }
    }

    pub(in crate::desktop) fn run_scan(&mut self, preview: bool, ctx: &egui::Context) {
        if self.scanner_busy() || (preview && self.scanner.series_pages().is_some()) {
            return;
        }
        if self.scanner.series_pages().is_none() {
            self.scanner.options.format = self.export_format;
        }
        let mut profile = self.scanner.profile();
        if !preview && !profile.valid() {
            self.edits.placement = super::Placement::Append;
            self.status = Status::message(
                "Check the output folder, template and scan settings before scanning.",
            );
            return;
        }
        if let Some(request) = self.scanner.request(preview) {
            profile.request = Some(request);
            let cancel = Arc::new(AtomicBool::new(false));
            self.show_scanner_preview(true);
            self.scanner.live_preview = None;
            if let Some(session) = &mut self.scanner.series {
                session.start_transfer();
            }
            self.scanner.refresh_at = None;
            self.start(
                Operation::Scan {
                    profile: Box::new(profile),
                    cancel: cancel.clone(),
                },
                ctx,
            );
            self.scanner.cancel = self.worker.is_some().then_some(cancel);
        }
        if self.worker.is_none() {
            self.edits.placement = super::Placement::Append;
        }
    }

    pub(in crate::desktop) fn cancel_scan(&mut self) {
        if self.scanner.feeder_batches().is_some() && self.scanner.cancel.is_none() {
            self.finish_series();
            return;
        }
        if let Some(cancel) = &self.scanner.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn found_scanners(
        &mut self,
        result: Result<Vec<Scanner>, ScannerError>,
        ctx: &egui::Context,
    ) {
        let result = self.include_network(result);
        match result {
            Ok(devices) => {
                let previous = self
                    .scanner
                    .devices
                    .get(self.scanner.device)
                    .map(|scanner| &scanner.id);
                let previous = self
                    .preferences
                    .pending
                    .as_ref()
                    .and_then(|p| p.request.as_ref())
                    .map(|r| &r.scanner_id)
                    .or(previous);
                let index = devices
                    .iter()
                    .position(|scanner| Some(&scanner.id) == previous)
                    .unwrap_or_default();
                self.scanner.devices = devices;
                if self.scanner.devices.is_empty() {
                    self.scanner.status =
                        Status::message("No scanner found. Connect a scanner and refresh.");
                } else {
                    self.choose_scanner(index, ctx);
                }
            }
            Err(error) => {
                self.scanner.devices.clear();
                self.scanner.status = Status::failure("Scanner discovery failed.", &error);
            }
        }
    }

    pub(super) fn found_sources(&mut self, result: Result<Vec<Source>, ScannerError>) {
        match result {
            Ok(sources) => {
                self.scanner.sources = sources;
                self.scanner.reset_for_source(0);
                self.restore_profile();
                if self.scanner.sources.is_empty() {
                    self.scanner.status =
                        Status::message("This device did not report a scan source.");
                }
            }
            Err(error) => {
                self.scanner.status = Status::failure("Could not read the scan sources.", &error)
            }
        }
    }

    pub(super) fn finished_scan(
        &mut self,
        preview: bool,
        result: Result<Acquisition, ScannerError>,
        ctx: &egui::Context,
    ) {
        let cancel_requested = self
            .scanner
            .cancel
            .take()
            .is_some_and(|cancel| cancel.load(Ordering::Relaxed));
        self.scanner.live_preview = None;
        if let Some(session) = &mut self.scanner.series {
            session.start_transfer();
        }
        let mut report = match result {
            Ok(report) => report,
            Err(ScannerError::FeederEmpty)
                if !cancel_requested && self.scanner.feeder_batches().is_some() =>
            {
                self.scanner.schedule_next(ctx);
                self.status = Status::message("Waiting for paper in the feeder.");
                return;
            }
            Err(error) => {
                if cancel_requested || self.scanner.feeder_batches().is_some() {
                    let _ = self.scanner.end_series();
                }
                self.edits.placement = super::Placement::Append;
                self.status = Status::failure("Scan failed.", &error);
                return;
            }
        };
        report.canceled |= cancel_requested;
        let count = report.batch.pages.len();
        if self.scanner.feeder_batches().is_some() && !report.canceled {
            if count == 0
                && report.batch.failures.is_empty()
                && matches!(report.issue, None | Some(ScannerError::FeederEmpty))
            {
                self.scanner.schedule_next(ctx);
                self.status = Status::message("Waiting for paper in the feeder.");
                return;
            }
            if report.issue.is_some() || !report.batch.failures.is_empty() {
                self.scanner.end_series();
            }
        }
        let dpi = self
            .scanner
            .request(preview)
            .and_then(|request| request.resolution)
            .map(|dpi| dpi as f32);
        if preview {
            if let Some(page) = report
                .batch
                .pages
                .into_iter()
                .next()
                .filter(|_| !report.canceled)
            {
                self.scanner.preview_dimensions = page.uncropped_dimensions();
                self.scanner.preview_dpi = page.dpi().map(|d| d[0]).or(dpi);
                self.scanner.frame_overview();
                self.scanner.preview =
                    Some(theme::texture(ctx, "scanner-preview", &page.preview()));
                self.scanner.overview_page = Some(page);
                self.status = Status::success("Scanner preview ready.");
            }
            for (_, error) in report.batch.failures {
                self.status.details.push(describe_error(&error));
                self.status.text = "Could not read the scan preview.".into();
            }
        } else if count > 0 || !report.batch.failures.is_empty() {
            let profile = self.scanner.profile();
            match profile.frame_batch(&report.batch.pages) {
                Ok(pages) => report.batch.pages = pages,
                Err(error) => report.batch.failures.push(("Scan framing".into(), error)),
            }
            let complete =
                !report.canceled && report.issue.is_none() && report.batch.failures.is_empty();
            self.add_scans(report.batch, complete, ctx);
        }
        self.edits.placement = super::Placement::Append;
        let canceled_series = if report.canceled {
            self.scanner.end_series()
        } else {
            None
        };
        if let Some(error) = &report.issue {
            self.status.details.push(describe_error(error));
            self.status.text = if preview || count == 0 {
                error.to_string()
            } else {
                format!(
                    "Kept {}. {}",
                    Status::quantity(count, "scanned page"),
                    error
                )
            };
            self.status.success = false;
        } else if report.canceled && self.status.details.is_empty() {
            self.status = if let Some(kept) = canceled_series {
                let noun = if kept == 1 { "page" } else { "pages" };
                Status::message(format!("Series canceled. Kept {kept} completed {noun}."))
            } else if preview || count == 0 {
                Status::message("Scan canceled.")
            } else {
                Status::message(format!(
                    "Scan canceled. Kept {}.",
                    Status::quantity(count, "completed page")
                ))
            };
        }
    }

    pub(in crate::desktop) fn open_printer(&mut self, ctx: &egui::Context) {
        if printer::AVAILABLE && self.worker.is_none() && !self.document.pages().is_empty() {
            if self.printer.visible {
                crate::desktop::layout::focus(ctx, crate::desktop::layout::PRINT_WINDOW);
                return;
            }
            self.printer.scope = super::PrintScope::initial(self);
            self.printer.visible = true;
            self.refresh_printers(ctx);
        }
    }

    pub(in crate::desktop) fn refresh_printers(&mut self, ctx: &egui::Context) {
        self.start(Operation::DiscoverPrinters, ctx);
    }

    pub(super) fn found_printers(&mut self, result: Result<Vec<Printer>, PrinterError>) {
        match result {
            Ok(devices) => {
                let previous = self
                    .printer
                    .devices
                    .get(self.printer.device)
                    .map(|printer| &printer.name);
                self.printer.device = devices
                    .iter()
                    .position(|printer| Some(&printer.name) == previous)
                    .or_else(|| devices.iter().position(|printer| printer.is_default))
                    .unwrap_or_default();
                self.printer.devices = devices;
                if self.printer.devices.is_empty() {
                    self.status = Status::message(
                        "No direct printer found. Connect a printer or export a PDF.",
                    );
                }
            }
            Err(error) => {
                self.printer.devices.clear();
                self.status = Status::failure("Printer discovery failed.", &error);
            }
        }
    }

    pub(in crate::desktop) fn run_print(&mut self, ctx: &egui::Context) {
        let Some(printer) = self.printer.devices.get(self.printer.device) else {
            return;
        };
        let pages = self.printer.scope.pages(self);
        if pages.is_empty() {
            self.status = Status::message("Select pages or change the print range.");
            return;
        }
        self.start(
            Operation::Print(PrintRequest {
                printer: printer.name.clone(),
                pages,
                copies: self.printer.copies,
                orientation: self.printer.orientation,
            }),
            ctx,
        );
    }

    pub(super) fn finished_print(&mut self, result: Result<i32, PrinterError>) {
        match result {
            Ok(id) => {
                self.printer.visible = false;
                self.status = Status::success(format!("Print job {id} queued."));
            }
            Err(error) => self.status = Status::failure("Could not submit the print job.", &error),
        }
    }
}
