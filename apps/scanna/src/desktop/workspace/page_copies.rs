//! Scope optional image copies to a single scan or series.

use super::{ScanPanel, Status, Workspace, status::describe_error};
use eframe::egui;
use scanna::{Acquisition, BatchFailure, PageCopies, ScannerError};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};

const COPY_GUIDANCE: &str =
    "These images are unencrypted. Later edits to the document do not change them.";

/// Remember every committed path until the current series ends.
pub(super) struct CopySession {
    pub(super) request: PageCopies,
    files: Arc<[PathBuf]>,
    published: Vec<PathBuf>,
    incoming: mpsc::Receiver<PathBuf>,
    following: bool,
}

impl CopySession {
    fn new(request: PageCopies, ctx: &egui::Context) -> Self {
        let (sender, incoming) = mpsc::channel();
        let refresh = ctx.clone();
        let request = request.on_saved(move |path| {
            if sender.send(path.to_owned()).is_ok() {
                refresh.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
        Self {
            request,
            files: Arc::default(),
            published: Vec::new(),
            incoming,
            following: false,
        }
    }

    fn collect_paths(&mut self) {
        self.published.extend(self.incoming.try_iter());
    }

    fn include_previous(&mut self, report: &mut Status) {
        if !self.files.is_empty() {
            report.files = [self.files.as_ref(), report.files.as_ref()].concat().into();
        }
        // The writer has joined. Include any messages that arrived after the last frame.
        self.collect_paths();
        self.files = report.files.clone();
    }
}

impl ScanPanel {
    pub(super) fn receive_copies(&mut self) {
        if let Some(session) = &mut self.copies {
            session.collect_paths();
        }
    }

    pub(in crate::desktop) fn followed_copies(&self) -> Option<&[PathBuf]> {
        self.transfer.as_ref()?;
        self.copies
            .as_ref()
            .filter(|session| session.following)
            .map(|session| session.published.as_slice())
    }

    pub(in crate::desktop) fn follow_report(&mut self, report: Option<&Status>) {
        if let Some(session) = &mut self.copies {
            session.following = report.is_some_and(|report| {
                !report.files.is_empty() && Arc::ptr_eq(&report.files, &session.files)
            });
        }
    }
}

impl Workspace {
    /// Returns committed image paths in the current copy session while a transfer is active.
    ///
    /// An empty slice means that the first copy is still pending.
    /// The desktop collects notifications before drawing. Use [Self::saved_files] after the transfer.
    pub fn active_page_copies(&self) -> Option<&[PathBuf]> {
        self.active_scan()?;
        self.scanner
            .copies
            .as_ref()
            .map(|session| session.published.as_slice())
    }

    pub(in crate::desktop) fn follow_active_copies(&mut self) -> bool {
        if self.scanner.transfer.is_none() {
            return false;
        }
        let Some(session) = &mut self.scanner.copies else {
            return false;
        };
        if !session.following {
            self.selected_export = 0;
            session.following = true;
        }
        self.operation_details = Some(Status::message("Page copies"));
        true
    }

    pub(in crate::desktop) fn scan_with_copies(
        &mut self,
        copies: PageCopies,
        series: bool,
        ctx: &egui::Context,
    ) {
        if self.scanner_busy() || self.scanner.series.is_some() {
            return;
        }
        self.scanner.copies = Some(CopySession::new(copies, ctx));
        if series {
            self.start_series(ctx);
        } else {
            self.run_scan(false, ctx);
        }
        if self.scanner.transfer.is_none() && self.scanner.series.is_none() {
            self.scanner.copies = None;
        }
    }

    pub(super) fn finish_with_copies(
        &mut self,
        preview: bool,
        result: Result<Acquisition, ScannerError>,
        copies: Option<Result<Vec<PathBuf>, BatchFailure>>,
        ctx: &egui::Context,
    ) {
        let following = self.scanner.followed_copies().is_some();
        let previous = self
            .scanner
            .copies
            .as_ref()
            .map(|session| session.files.clone());
        // A disconnected result channel can still have delivered paths to the workspace.
        let disconnected = copies.is_none() && self.scanner.copies.is_some();
        let copies = copies.or_else(|| {
            self.scanner.receive_copies();
            let session = self.scanner.copies.as_ref()?;
            Some(Ok(session
                .published
                .iter()
                .skip(session.files.len())
                .cloned()
                .collect()))
        });
        self.apply_copy_result(preview, result, copies, ctx);
        if disconnected {
            self.scanner.end_series();
        } else if self.scanner.series.is_none() {
            self.scanner.copies = None;
        }
        if following {
            let mut report = self.status.clone();
            if report.files.is_empty()
                && let Some(previous) = previous
            {
                report.files = previous;
            }
            if report.text.is_empty() {
                report.text = "No page copies saved.".into();
            }
            self.operation_details = Some(report);
        }
    }

    fn apply_copy_result(
        &mut self,
        preview: bool,
        mut result: Result<Acquisition, ScannerError>,
        copies: Option<Result<Vec<PathBuf>, BatchFailure>>,
        ctx: &egui::Context,
    ) {
        let Some(copies) = copies else {
            self.finished_scan(preview, result, ctx);
            return;
        };
        let mut report = match copies {
            Ok(paths) if paths.is_empty() => {
                self.finished_scan(preview, result, ctx);
                return;
            }
            Ok(paths) => Status::saved(paths),
            Err(failure) => {
                let mut status = Status::failure("Page copies stopped.", &failure.reason);
                status.files = failure.committed;
                status.destination = failure.destination;
                status.guidance = "Check the copy folder and available space. Review the open pages before scanning again.";
                // Stop automatic feeding and export while preserving the original captures.
                if let Ok(transfer) = &mut result {
                    transfer
                        .batch
                        .failures
                        .push(("Page copies".into(), failure.reason));
                } else if let Err(error) = &result {
                    status.details.push(describe_error(error));
                }
                status
            }
        };
        let added = report.files.len();
        if let Some(session) = &mut self.scanner.copies {
            session.include_previous(&mut report);
        }
        self.finished_scan(preview, result, ctx);
        if !report.success {
            self.scanner.end_series();
            let mut failed = report;
            for detail in &self.status.details {
                if !failed.details.contains(detail) {
                    failed.details.push(detail.clone());
                }
            }
            let count = self.document.pages().len();
            if count > 0 {
                failed
                    .text
                    .push_str(&format!(" {} still open.", Status::quantity(count, "page")));
            }
            self.record_export(failed);
        } else {
            report.saved_title = Some("Page copies saved");
            report.guidance = COPY_GUIDANCE;
            let count = match added {
                1 => "1 page copy".to_owned(),
                total => format!("{total} page copies"),
            };
            self.status.files = report.files.clone();
            self.status.saved_title = report.saved_title;
            if self.status.success && self.status.guidance.is_empty() {
                self.status.guidance = report.guidance;
            }
            self.status.text.push_str(&format!(" {count} saved."));
            self.last_export = Some(report);
        }
    }
}
