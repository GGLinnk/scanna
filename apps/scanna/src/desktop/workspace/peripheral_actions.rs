use std::time::{Duration, Instant};

use eframe::egui;

use crate::{
    printer::{self, PrintQueue, PrintRequest, PrinterError},
    scanner::{self, Acquisition, Scanner, ScannerError, Source},
};

use super::{Operation, Status, Worker, Workspace, status::describe_error, theme};
use crate::desktop::worker::Outcome;

const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(450);

fn lookup_failure(summary: &'static str, error: &ScannerError, retry: &'static str) -> Status {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    if matches!(error, ScannerError::SaneQueryTimeout { .. }) {
        let mut status = Status::failure("The scanner did not respond in time.", error);
        status.guidance = retry;
        return status;
    }
    Status::failure(summary, error)
}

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
            || self.scanner.transfer.is_some()
            || self.scanner.series_pages().is_some()
        {
            return;
        }
        self.remember_source();
        self.scanner.unload_sources();
        self.start_discovery(Operation::DiscoverScanners, ctx);
    }

    pub(in crate::desktop) fn choose_scanner(&mut self, index: usize, ctx: &egui::Context) {
        if self.scanner.series_pages().is_some() {
            return;
        }
        if let Some(device) = self.scanner.devices.get(index).cloned() {
            self.connect_device(device, ctx);
        }
    }

    pub(super) fn connect_device(&mut self, device: Scanner, ctx: &egui::Context) {
        if let Some(request) = self
            .preferences
            .pending
            .as_ref()
            .and_then(|p| p.request.as_ref())
            && request.scanner_id != device.id
        {
            self.preferences.pending = None;
            self.scanner.forget_source();
        }
        self.scanner.select_device(device.clone());
        self.scanner.unload_sources();
        self.start_discovery(Operation::ReadScanSources(device), ctx);
    }

    pub(in crate::desktop) fn select_source(&mut self, index: usize) {
        if self.scanner.series_pages().is_some() || index >= self.scanner.sources.len() {
            return;
        }
        if self.preferences.pending.take().is_some() {
            self.scanner.status = Status::default();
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
        if !self.scanner_busy() && (self.scanner.begin_series() || self.scanner.begin_feeder()) {
            self.edits.placement = None;
            self.run_scan(false, ctx);
            if self.worker.is_none() {
                let _ = self.scanner.end_series();
            }
        }
    }

    pub(in crate::desktop) fn can_finish_series(&self) -> bool {
        self.series().is_some_and(|session| {
            self.active_scan().map_or_else(
                || self.worker.is_none(),
                |scan| !scan.cancellation_requested() && !session.finish_requested(),
            )
        })
    }

    pub(in crate::desktop) fn finish_series(&mut self) {
        if self.scanner.transfer.is_none()
            && let Some(series) = self.scanner.take_series()
        {
            let summary = Status::series_progress(&series, None);
            self.status = Status::success(format!("Series finished. {summary}."));
        }
    }

    pub(in crate::desktop) fn run_scan(&mut self, preview: bool, ctx: &egui::Context) {
        if self.scanner_busy()
            || self.scanner.group_draft.is_some()
            || self
                .series()
                .is_some_and(|session| preview || session.finish_requested())
        {
            return;
        }
        if self.scanner.series_pages().is_none() {
            self.scanner.options.format = self.export_format;
        }
        let mut profile = self
            .edits
            .placement
            .as_ref()
            .map_or_else(|| self.scanner.profile(), |pending| pending.profile.clone());
        if !preview && !profile.valid() {
            self.edits.placement = None;
            self.status = Status::message(
                "Check the output folder, template and scan settings before scanning.",
            );
            return;
        }
        if preview {
            profile.request = self.scanner.request(true);
        }
        if profile.request.is_some() {
            self.show_scanner_preview(true);
            self.scanner.live_preview = None;
            if let Some(session) = &mut self.scanner.series {
                session.start_transfer();
            }
            self.scanner.refresh_at = None;
            self.status = Status::default();
            match Worker::scan(
                profile,
                self.scanner.back_side,
                self.scanner.copies.as_ref().map(|session| &session.request),
                ctx,
            ) {
                Ok((worker, transfer)) => {
                    self.worker = Some(worker);
                    self.scanner.transfer = Some(transfer);
                }
                Err(error) => {
                    self.scanner.pause_after_failure();
                    self.status = Status::failure("Could not start the scan.", &error);
                }
            }
        }
        if self.worker.is_none() {
            self.edits.placement = None;
        }
    }

    pub(in crate::desktop) fn cancel_scan(&mut self) {
        if self.scanner.feeder_batches().is_some() && self.scanner.transfer.is_none() {
            self.finish_series();
            return;
        }
        if let Some(transfer) = &self.scanner.transfer {
            transfer.cancel();
        }
    }

    pub(super) fn found_scanners(
        &mut self,
        result: Result<Vec<Scanner>, ScannerError>,
        ctx: &egui::Context,
    ) {
        let previous = self
            .preferences
            .pending
            .as_ref()
            .and_then(|profile| profile.request.as_ref())
            .map(|request| &request.scanner_id)
            .or_else(|| self.scanner.selected_device().map(|device| &device.id))
            .or(self.scanner.missing.as_ref())
            .cloned();
        match self.include_network(result) {
            Ok(devices) => {
                self.scanner.devices = devices;
                if let Some(id) = previous {
                    if let Some(index) = self
                        .scanner
                        .devices
                        .iter()
                        .position(|device| device.id == id)
                    {
                        self.choose_scanner(index, ctx);
                    } else {
                        self.scanner.disconnect(id);
                        self.scanner.status =
                            Status::message("Scanner offline. Refresh or choose another device.");
                    }
                } else if self.scanner.devices.is_empty() {
                    self.scanner.status =
                        Status::message("No scanner found. Connect a scanner and refresh.");
                } else {
                    self.choose_scanner(0, ctx);
                }
            }
            Err(error) => {
                if let Some(id) = previous {
                    self.scanner.disconnect(id);
                }
                self.scanner.devices.clear();
                self.scanner.status = lookup_failure(
                    "Scanner discovery failed.",
                    &error,
                    "Check the connection and choose Refresh.",
                );
            }
        }
    }

    pub(super) fn found_sources(&mut self, result: Result<Vec<Source>, ScannerError>) {
        match result {
            Ok(sources) => {
                self.scanner.sources = sources;
                if self
                    .preferences
                    .pending
                    .as_ref()
                    .is_none_or(|profile| profile.request.is_none())
                {
                    self.scanner.reset_for_source(0);
                }
                self.restore_profile();
                if self.scanner.sources.is_empty() {
                    self.scanner.status =
                        Status::message("This device did not report a scan source.");
                }
            }
            Err(error) => {
                self.scanner.status = lookup_failure(
                    "Could not read the scan sources.",
                    &error,
                    "Check the connection and choose Reload scan sources.",
                );
            }
        }
    }

    fn empty_feeder(&mut self, ctx: &egui::Context) {
        if self
            .series()
            .is_some_and(scanna::ScanSeries::finish_requested)
        {
            self.finish_series();
        } else {
            self.scanner.schedule_next(ctx);
            self.status = Status::message("Waiting for paper in the feeder.");
        }
    }

    pub(super) fn finished_scan(
        &mut self,
        preview: bool,
        result: Result<Acquisition, ScannerError>,
        ctx: &egui::Context,
    ) {
        let placement = self.edits.placement.take();
        let cancel_requested = self
            .scanner
            .transfer
            .take()
            .is_some_and(|scan| scan.cancellation_requested());
        self.scanner.live_preview = None;
        if let Some(session) = &mut self.scanner.series {
            session.start_transfer();
        }
        let request = self.scanner.request(preview);
        let feeder_duplex = request.as_ref().and_then(|scan| scan.feeder_duplex);
        let mut report = match result {
            Ok(report) => report,
            Err(ScannerError::FeederEmpty)
                if !cancel_requested && self.scanner.feeder_batches().is_some() =>
            {
                self.empty_feeder(ctx);
                return;
            }
            Err(error) => {
                let kept = self.scanner.series_pages();
                if cancel_requested
                    || self.scanner.feeder_batches().is_some()
                    || self
                        .series()
                        .is_some_and(scanna::ScanSeries::finish_requested)
                    || matches!(error, ScannerError::Area | ScannerError::SourceMissing)
                {
                    self.scanner.end_series();
                } else {
                    self.scanner.pause_after_failure();
                }
                if placement.is_some() {
                    self.show_scanner_preview(false);
                }
                self.status = Status::scan_failure(&error, 0, feeder_duplex, kept);
                return;
            }
        };
        report.canceled |= cancel_requested;
        if placement.is_some() && report.batch.pages.is_empty() {
            self.show_scanner_preview(false);
            self.status = Status::message("No pages received. The document is unchanged.");
        }
        if self.scanner.feeder_batches().is_some()
            && !report.canceled
            && report.batch.pages.is_empty()
            && report.batch.failures.is_empty()
            && matches!(report.issue, None | Some(ScannerError::FeederEmpty))
        {
            self.empty_feeder(ctx);
            return;
        }
        let mut retained = 0;
        let mut framing_failed = false;
        let mut failed = !report.batch.failures.is_empty();
        if preview {
            let dpi = request
                .and_then(|scan| scan.resolution)
                .map(|dpi| dpi as f32);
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
                self.status.success = false;
            }
        } else if !report.batch.pages.is_empty() || failed {
            let profile = placement
                .as_ref()
                .map_or_else(|| self.scanner.profile(), |pending| pending.profile.clone());
            let filter = feeder_duplex == Some(true) && self.skips_blank_backs();
            let skipped = match super::editing::frame_transfer(&mut report, &profile, filter) {
                Ok(skipped) => skipped,
                Err(error) => {
                    framing_failed = true;
                    report.batch.failures.push(("Scan framing".into(), error));
                    None
                }
            };
            retained = report.batch.pages.len();
            failed = !report.batch.failures.is_empty();
            let complete = !report.canceled && report.issue.is_none() && !failed;
            if complete && let Some(pending) = placement {
                self.process_placement(pending, report.batch.pages, skipped, ctx);
            } else {
                let unfiltered = skipped.map(|mut batch| {
                    let mut original = self.document.clone();
                    if let Some(series) = &self.scanner.series {
                        series.tag(&mut batch.views);
                    }
                    original.append(batch.views);
                    (original, batch.count)
                });
                self.add_scans(report.batch, complete, ctx);
                if let Some((original, count)) = unfiltered {
                    self.remember(original);
                    self.status.report_skipped_backs(count);
                }
            }
        }
        // Keep the frozen regions and group until the last completed sheet is in the document.
        let ended = if report.canceled || report.issue.is_some() || failed {
            self.scanner.end_series()
        } else {
            None
        };
        if let Some(error) = &report.issue {
            let mut status = Status::scan_failure(error, retained, feeder_duplex, ended);
            if failed {
                status.details.append(&mut self.status.details);
            }
            self.status = status;
        } else if failed && !preview {
            let summary = if framing_failed {
                self.status.guidance = "Check the crop areas before saving the original scans.";
                "Could not apply the crop areas."
            } else {
                "Could not read the next page."
            };
            self.status.text = Status::scan_summary(summary, retained, ended);
        } else if report.canceled && !failed {
            self.status = if let Some(kept) = ended {
                Status::message(format!(
                    "Series canceled. Kept {}.",
                    Status::quantity(kept, "page")
                ))
            } else if retained == 0 {
                Status::message("Scan canceled.")
            } else {
                Status::message(format!(
                    "Scan canceled. Kept {}.",
                    Status::quantity(retained, "page")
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
            self.printer.range.clear();
            self.printer.viewer = Default::default();
            self.printer.group = None;
            self.printer.visible = true;
            self.refresh_printers(ctx);
        }
    }

    pub(in crate::desktop) fn refresh_printers(&mut self, ctx: &egui::Context) {
        self.start(Operation::DiscoverPrinters, ctx);
    }

    pub(super) fn found_printers(&mut self, result: Result<Vec<PrintQueue>, PrinterError>) {
        match result {
            Ok(devices) => {
                self.printer.refresh(devices);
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
        let Some(queue) = self.printer.selected() else {
            self.status = Status::message("Select a printer before printing.");
            return;
        };
        if queue.state.rejects_jobs() {
            self.status = Status::message("This printer is not accepting jobs.");
            return;
        }
        let pages = self.printer.scope.pages(self);
        if pages.is_empty() {
            self.status = Status::message("Select pages or change the print range.");
            return;
        }
        self.start(
            Operation::Print(PrintRequest {
                printer: queue.printer.name.clone(),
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
                self.printer.viewer = Default::default();
                self.status = Status::success(format!("Print job {id} queued."));
            }
            Err(error) => {
                self.status = Status::failure(
                    "Print job unconfirmed. Check the queue before retrying.",
                    &error,
                );
            }
        }
    }
}
