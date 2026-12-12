mod movement;
mod placement;
mod revision;
use placement::PendingScan;

use super::{Operation, Status, Workspace};
use crate::desktop::worker::AdjustmentResult;
use eframe::egui;
use revision::Revision;
use scanna::{Cleanup, Document, GroupTarget, ImportBatch, Page, PageSelection};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum Placement {
    After,
    Replace,
}

#[derive(Default)]
pub(in crate::desktop) struct Edits {
    pub marked: BTreeSet<usize>,
    range_anchor: Option<usize>,
    pub page_list: Option<String>,
    pub group_finder: Option<crate::desktop::layout::GroupFinder>,
    pub group_name: String,
    pub group_target: Option<GroupTarget>,
    pub text: Option<String>,
    pub adjusting: bool,
    pub focus_curve: bool,
    pub(super) placement: Option<PendingScan>,
    pub cropping: bool,
    pub history: Vec<Revision>,
    pub future: Vec<Revision>,
    pub removed: bool,
    pub scroll_to_page: bool,
    pub dragged: Option<usize>,
    pub page_regions: Vec<[f32; 4]>,
    pub page_region: usize,
    pub(super) after_scan: bool,
}

impl Workspace {
    pub(in crate::desktop) fn changed(&mut self, ctx: &egui::Context) {
        if let Some(series) = &mut self.scanner.series {
            series.recount(self.document.pages());
        }
        self.dirty = true;
        self.clear_selection();
        self.edits.page_regions.clear();
        self.edits.page_region = 0;
        self.edits.cropping = false;
        self.edits.scroll_to_page = true;
        self.thumbnails.clear();
        self.show_scanner_preview(self.document.pages().is_empty());
        self.canvas.reset();
        self.refresh_preview(ctx);
    }

    pub(in crate::desktop) fn indices(&self) -> Vec<usize> {
        if self.edits.marked.is_empty() {
            self.document.selection().into_iter().collect()
        } else {
            self.edits.marked.iter().copied().collect()
        }
    }

    pub(in crate::desktop) fn output_selection(&self) -> impl Iterator<Item = &Page> {
        let pages = self.document.pages();
        let all = self
            .edits
            .marked
            .is_empty()
            .then_some(pages)
            .into_iter()
            .flatten();
        all.chain(self.marked_pages())
    }

    pub(super) fn marked_pages(&self) -> impl Iterator<Item = &Page> {
        self.edits
            .marked
            .iter()
            .filter_map(|&index| self.document.pages().get(index))
    }

    pub(in crate::desktop) fn output_pages(&self) -> Vec<Page> {
        self.output_selection().cloned().collect()
    }

    pub(in crate::desktop) fn clear_selection(&mut self) {
        self.edits.range_anchor = None;
        self.edits.marked.clear();
    }

    pub(in crate::desktop) fn select_all(&mut self) {
        self.edits.range_anchor = None;
        self.edits.marked = (0..self.document.pages().len()).collect();
    }

    pub(in crate::desktop) fn mark(
        &mut self,
        index: usize,
        modifiers: egui::Modifiers,
        ctx: &egui::Context,
    ) {
        if index >= self.document.pages().len() {
            return;
        }
        let first = self.document.selection().unwrap_or(index);
        if modifiers.shift {
            let anchor = self.edits.range_anchor.unwrap_or(first);
            self.select(index, ctx);
            self.edits.range_anchor = Some(anchor);
            self.edits.marked = (anchor.min(index)..=anchor.max(index)).collect();
            return;
        }
        if !modifiers.command {
            self.select(index, ctx);
            return;
        }
        let mut selected = std::mem::take(&mut self.edits.marked);
        if selected.is_empty() {
            selected.insert(first);
        }
        if !selected.insert(index) {
            selected.remove(&index);
        }
        let focus = if selected.contains(&index) {
            index
        } else {
            selected.first().copied().unwrap_or(index)
        };
        self.select(focus, ctx);
        self.edits.marked = selected;
    }

    pub(in crate::desktop) fn group_selection(&self) -> Option<PageSelection> {
        let indices = self.indices();
        if *indices.last()? >= self.document.pages().len() {
            return None;
        }
        PageSelection::from_indices(indices).ok()
    }

    pub(in crate::desktop) fn group_pages(&mut self, target: &GroupTarget, name: &str) -> bool {
        let Some(current) = self.group_selection() else {
            return false;
        };
        if self.worker.is_some() || !target.would_change(name) {
            return false;
        }
        let original = self.document.clone();
        if target.apply(&mut self.document, &current, name) != Ok(true) {
            return false;
        }
        self.remember(original);
        self.dirty = true;
        self.status = Status::success(if name.trim().is_empty() {
            "Group cleared."
        } else {
            "Pages grouped."
        });
        true
    }

    pub(in crate::desktop) fn select_group(&mut self, name: &str, ctx: &egui::Context) -> bool {
        let pages = self.document.pages();
        let Some(selection) = PageSelection::for_group(pages, name) else {
            return false;
        };
        let Ok(indices) = selection.indices(pages) else {
            return false;
        };
        self.select_indices(indices.collect(), ctx);
        true
    }

    pub(in crate::desktop) fn select_indices(
        &mut self,
        indices: BTreeSet<usize>,
        ctx: &egui::Context,
    ) {
        if let Some(&first) = indices.first() {
            self.select(first, ctx);
        }
        self.edits.marked = indices;
    }

    pub(in crate::desktop) fn rotate(&mut self, clockwise: bool, ctx: &egui::Context) {
        let Some(current) = self.document.selection() else {
            return;
        };
        let indices = self.indices();
        if !self.edits.page_regions.is_empty()
            && indices.contains(&current)
            && let Some(page) = self.document.page()
        {
            let Ok(rotated) = page.rotated_regions(&self.edits.page_regions, clockwise) else {
                self.status = Status::message("Check the crop areas before rotating the page.");
                return;
            };
            self.checkpoint();
            self.edits.page_regions = rotated;
        } else {
            self.checkpoint();
        }
        for index in indices {
            self.document.select(index);
            self.document.rotate(clockwise);
        }
        self.document.select(current);
        self.show_scanner_preview(false);
        self.edits.cropping = false;
        self.dirty = true;
        self.canvas.reset();
        self.refresh_preview(ctx);
    }

    pub(in crate::desktop) fn remove(&mut self, ctx: &egui::Context) {
        if self.document.page().is_none() {
            return;
        }
        self.checkpoint();
        for index in self.indices().into_iter().rev() {
            self.document.select(index);
            self.document.remove();
        }
        self.edits.removed = true;
        self.changed(ctx);
        self.status = Status::message("Selection removed.");
    }

    pub(in crate::desktop) fn can_adjust(&self) -> bool {
        self.worker.is_none()
            && self.scanner.series_pages().is_none()
            && self.document.page().is_some()
            && self.scanner.options.cleanup != Cleanup::default()
    }

    pub(in crate::desktop) fn adjust(&mut self, ctx: &egui::Context, all: bool) {
        let indices = if all {
            (0..self.document.pages().len()).collect()
        } else {
            self.indices()
        };
        self.adjust_indices(indices, ctx);
    }

    fn adjust_indices(&mut self, indices: Vec<usize>, ctx: &egui::Context) {
        let pages = indices
            .into_iter()
            .filter_map(|i| self.document.pages().get(i).cloned().map(|p| (i, p)))
            .collect();
        self.start(
            Operation::Adjust {
                pages,
                cleanup: self.scanner.profile().cleanup,
                recognition: self.scanner.options.export.recognition.clone(),
            },
            ctx,
        );
    }

    pub(super) fn finish_adjustments(&mut self, result: AdjustmentResult, ctx: &egui::Context) {
        if let Some(pending) = self.edits.placement.take() {
            self.finish_placement(pending, result, ctx);
            return;
        }
        let after_scan = std::mem::take(&mut self.edits.after_scan);
        match result {
            Err(error) => {
                if after_scan {
                    self.scanner.end_series();
                }
                self.status = Status::failure("Processing failed. Originals kept.", &error)
            }
            Ok(changes) => {
                let mut retained = Vec::new();
                let count = changes.len();
                self.checkpoint();
                for (index, page) in changes.into_iter().rev() {
                    if let Some(page) = page {
                        retained.push(page.clone());
                        self.document.replace(index, page);
                    } else {
                        self.document.select(index);
                        self.document.remove();
                    }
                }
                retained.reverse();
                self.changed(ctx);
                self.status = Status::success(format!(
                    "Processed {}. Kept {}.",
                    Status::quantity(count, "page"),
                    retained.len()
                ));
                if after_scan {
                    self.completed_pages(retained, ctx);
                }
            }
        }
    }

    pub(super) fn add_scans(
        &mut self,
        mut batch: ImportBatch,
        complete: bool,
        ctx: &egui::Context,
    ) {
        if batch.pages.is_empty() {
            self.add_batch(batch, ctx);
            return;
        }
        let profile = self.scanner.profile();
        if let Some(series) = &mut self.scanner.series {
            series.tag(&mut batch.pages);
            series.record(batch.pages.len());
        }
        let added = batch.pages.len();
        let at = self.document.pages().len();
        self.add_batch(batch, ctx);
        if complete && profile.cleanup != Cleanup::default() {
            let indices: Vec<_> = (at..at + added).collect();
            self.adjust_indices(indices, ctx);
            self.edits.after_scan = self.worker.is_some();
            if !self.edits.after_scan {
                self.scanner.end_series();
            }
        } else if complete {
            self.completed_pages(self.document.pages()[at..].to_vec(), ctx);
        }
    }

    fn completed_pages(&mut self, pages: Vec<Page>, ctx: &egui::Context) {
        let profile = self.scanner.profile();
        if let Some(session) = &mut self.scanner.series {
            let feeder = session.batches().is_some();
            if session.finish_capture() {
                self.scanner.schedule_next(ctx);
            } else if feeder {
                self.finish_series();
            } else {
                self.end_series(ctx);
            }
            if !feeder {
                return;
            }
        }
        self.auto_export(pages, profile, ctx);
    }

    fn auto_export(&mut self, pages: Vec<Page>, profile: scanna::ScanProfile, ctx: &egui::Context) {
        if profile.output.automatic && !pages.is_empty() {
            self.start(
                Operation::BatchExport {
                    password: None,
                    pages,
                    profile: Box::new(profile),
                    name: self
                        .preferences
                        .store
                        .active
                        .clone()
                        .unwrap_or_else(|| "Default".into()),
                },
                ctx,
            );
        }
    }

    pub(in crate::desktop) fn end_series(&mut self, ctx: &egui::Context) {
        let Some(series) = &self.scanner.series else {
            return;
        };
        if self.worker.is_some() || self.scanner.cancel.is_some() {
            return;
        }
        if series.batches().is_some() {
            self.finish_series();
            return;
        }
        let profile = series.profile().clone();
        let pages: Vec<_> = self
            .document
            .pages()
            .iter()
            .filter(|page| series.contains(page))
            .cloned()
            .collect();
        self.finish_series();
        if profile.output.automatic && !pages.is_empty() {
            self.start(
                Operation::BatchExport {
                    password: None,
                    pages,
                    profile: Box::new(profile),
                    name: self
                        .preferences
                        .store
                        .active
                        .clone()
                        .unwrap_or_else(|| "Default".into()),
                },
                ctx,
            );
        }
    }

    pub(in crate::desktop) fn recognize(&mut self, ctx: &egui::Context) {
        if self.document.page().is_some() {
            self.start(
                Operation::Recognize(
                    self.output_pages(),
                    self.scanner.options.export.recognition.clone(),
                ),
                ctx,
            );
        }
    }
}
