//! Pair physical sides before framing and retain a full revision for undo.

use super::{Page, PageSelection, Status, Workspace};
use eframe::egui;
use scanna::{Acquisition, DocumentError, ScanProfile};
use std::collections::BTreeSet;

pub(in crate::desktop::workspace) struct SkippedBacks {
    pub(in crate::desktop::workspace) views: Vec<Page>,
    pub(in crate::desktop::workspace) count: usize,
}

pub(in crate::desktop::workspace) fn frame_transfer(
    report: &mut Acquisition,
    profile: &ScanProfile,
    filter: bool,
) -> Result<Option<SkippedBacks>, DocumentError> {
    if filter {
        let all = report.batch.pages.clone();
        let count = report.skip_blank_backs();
        if count > 0 {
            // Leave all raw sides in the report if either framing operation fails.
            let kept = std::mem::replace(&mut report.batch.pages, all);
            let views = profile.frame_batch(&report.batch.pages)?;
            report.batch.pages = profile.frame_batch(&kept)?;
            return Ok(Some(SkippedBacks { views, count }));
        }
    }
    report.batch.pages = profile.frame_batch(&report.batch.pages)?;
    Ok(None)
}

impl Status {
    pub(in crate::desktop::workspace) fn report_skipped_backs(&mut self, count: usize) {
        if self.success {
            self.text.push_str(&format!(
                " Skipped {}.",
                Self::quantity(count, "blank back")
            ));
        }
    }
}

impl Workspace {
    pub(in crate::desktop) fn select_blank_backs(&mut self, ctx: &egui::Context) {
        let pages = self.document.pages();
        let scope = if self.edits.marked.is_empty() {
            PageSelection::all(pages).ok()
        } else {
            self.group_selection()
        };
        let Some(scope) = scope else {
            return;
        };
        let Ok(backs) = scope.blank_backs(pages) else {
            return;
        };
        let indices: BTreeSet<_> = backs.collect();
        if indices.is_empty() {
            self.status = Status::message("No blank backs found. Selection unchanged.");
            return;
        }
        let count = Status::quantity(indices.len(), "blank back");
        self.select_indices(indices, ctx);
        self.status = Status::success(format!("Selected {count}. Review before deleting."));
    }
}
