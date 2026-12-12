//! Scope optional image copies to a single scan or series.

use super::{Status, Workspace, status::describe_error};
use eframe::egui;
use scanna::{Acquisition, BatchFailure, PageCopies, ScannerError};
use std::path::PathBuf;

/// Remember every committed path until the current series ends.
pub(super) struct CopySession {
    pub(super) request: PageCopies,
    files: std::sync::Arc<[PathBuf]>,
}

impl CopySession {
    fn include_previous(&mut self, report: &mut Status) {
        if !self.files.is_empty() {
            report.files = [self.files.as_ref(), report.files.as_ref()].concat().into();
        }
        self.files = report.files.clone();
    }
}

impl Workspace {
    pub(in crate::desktop) fn scan_with_copies(
        &mut self,
        copies: PageCopies,
        series: bool,
        ctx: &egui::Context,
    ) {
        if self.scanner_busy() || self.scanner.series.is_some() {
            return;
        }
        self.scanner.copies = Some(CopySession {
            request: copies,
            files: Default::default(),
        });
        if series {
            self.start_series(ctx);
        } else {
            self.run_scan(false, ctx);
        }
        // Single transfers own the writer. Only a series can request another transfer.
        if self.scanner.series.is_none() {
            self.scanner.copies = None;
        }
    }

    pub(super) fn finish_with_copies(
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
            report.guidance =
                "These images are unencrypted. Later edits to the document do not change them.";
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
