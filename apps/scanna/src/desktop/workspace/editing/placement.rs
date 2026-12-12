use super::{
    AdjustmentResult, Cleanup, ImportBatch, Operation, Page, Placement, Status, Workspace,
};
use eframe::egui;
use scanna::{PageNumber, ScanProfile, ScanTarget};
use std::num::NonZeroUsize;

pub(in crate::desktop::workspace) struct PendingScan {
    target: ScanTarget,
    pub(in crate::desktop::workspace) profile: ScanProfile,
    originals: Vec<Page>,
    skipped: usize,
}

impl Workspace {
    pub(in crate::desktop) fn prepare_placement(&mut self, placement: Placement) -> bool {
        if self.scanner_busy() || self.scanner.series.is_some() {
            return false;
        }
        let Some(number) = self.document.selection().and_then(PageNumber::from_index) else {
            return false;
        };
        let target = match placement {
            Placement::After => ScanTarget::insert_after(&self.document, number),
            Placement::Replace => ScanTarget::rescan(&self.document, number),
        };
        let mut profile = self.scanner.profile();
        profile.format = self.export_format;
        let region = if placement == Placement::Replace && profile.regions.len() > 1 {
            self.scanner
                .region
                .checked_add(1)
                .and_then(NonZeroUsize::new)
        } else {
            None
        };
        match target.and_then(|target| target.prepare(&profile, region).map(|p| (target, p))) {
            Ok((target, profile)) => {
                self.edits.placement = Some(PendingScan {
                    target,
                    profile,
                    originals: Vec::new(),
                    skipped: 0,
                });
                true
            }
            Err(error) => {
                self.status = Status::failure("Cannot start this scan.", &error);
                false
            }
        }
    }

    pub(in crate::desktop::workspace) fn process_placement(
        &mut self,
        mut pending: PendingScan,
        pages: Vec<Page>,
        skipped: Option<super::blank_backs::SkippedBacks>,
        ctx: &egui::Context,
    ) {
        if let Some(batch) = skipped {
            pending.skipped = batch.count;
            pending.originals = batch.views;
        }
        if pending.profile.cleanup == Cleanup::default() {
            self.commit_placement(pending, pages, ctx);
            return;
        }
        // Keep the source views until cleanup succeeds, even if the worker stops.
        if pending.skipped == 0 {
            pending.originals.clone_from(&pages);
        }
        self.start(
            Operation::Adjust {
                pages: pages.into_iter().enumerate().collect(),
                cleanup: pending.profile.cleanup.clone(),
                recognition: pending.profile.export.recognition.clone(),
            },
            ctx,
        );
        if self.worker.is_some() {
            self.edits.placement = Some(pending);
        } else {
            self.recover_placement(pending.originals, self.status.clone(), ctx);
        }
    }

    pub(super) fn finish_placement(
        &mut self,
        pending: PendingScan,
        result: AdjustmentResult,
        ctx: &egui::Context,
    ) {
        match result {
            Ok(changes) => {
                let pages = changes.into_iter().filter_map(|(_, page)| page).collect();
                self.commit_placement(pending, pages, ctx);
            }
            Err(error) => {
                let status = Status::failure("Processing failed.", &error);
                self.recover_placement(pending.originals, status, ctx);
            }
        }
    }

    fn commit_placement(&mut self, pending: PendingScan, pages: Vec<Page>, ctx: &egui::Context) {
        let previous = self.document.clone();
        let committed = match pending.target.apply(&mut self.document, &pages) {
            Ok(views) => views.to_vec(),
            Err(error) => {
                let reason = if pages.is_empty() {
                    "No pages left after processing. Original kept."
                } else {
                    "The original page was kept."
                };
                let status = Status::failure(reason, &error);
                let recovery = if pending.skipped == 0 {
                    pages
                } else {
                    pending.originals
                };
                self.recover_placement(recovery, status, ctx);
                return;
            }
        };
        let unfiltered = (pending.skipped > 0).then(|| previous.clone());
        self.remember(previous);
        let marks = std::mem::take(&mut self.edits.marked);
        let anchor = self.edits.range_anchor;
        self.changed(ctx);
        self.status = if pending.target.is_rescan() {
            self.edits.marked = marks;
            self.edits.range_anchor = anchor;
            Status::success("Page replaced.")
        } else {
            Status::success(format!(
                "Inserted {}.",
                Status::quantity(committed.len(), "page")
            ))
        };
        if let Some(mut original) = unfiltered
            && pending
                .target
                .apply(&mut original, &pending.originals)
                .is_ok()
        {
            self.remember(original);
            self.status.report_skipped_backs(pending.skipped);
        }
        self.auto_export(committed, pending.profile, ctx);
    }

    pub(in crate::desktop::workspace) fn interrupt_placement(&mut self, ctx: &egui::Context) {
        if let Some(pending) = self.edits.placement.take() {
            self.recover_placement(pending.originals, Status::message("Scan interrupted."), ctx);
        }
    }

    fn recover_placement(&mut self, pages: Vec<Page>, mut status: Status, ctx: &egui::Context) {
        if pages.is_empty() {
            self.show_scanner_preview(false);
            self.refresh_preview(ctx);
        } else {
            let count = Status::quantity(pages.len(), "page");
            self.add_batch(
                ImportBatch {
                    pages,
                    failures: Vec::new(),
                },
                ctx,
            );
            status.text.push_str(&format!(" Kept {count} at the end."));
        }
        self.status = status;
    }
}
