mod blank_backs;
pub(super) use blank_backs::frame_transfer;
mod movement;
mod orientation;
pub(in crate::desktop) use orientation::SelectionOrientation;
mod placement;
mod revision;
use placement::PendingScan;

use super::{Operation, Status, Workspace};
use crate::desktop::worker::AdjustmentResult;
use eframe::egui;
use revision::Revision;
use scanna::{
    Cleanup, Document, GroupTarget, ImportBatch, Page, PageNumber, PageSelection, PageTurn,
};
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
    pub navigation: crate::desktop::layout::PageNavigation,
    pub page_list: Option<String>,
    pub page_side: Option<scanna::SheetSide>,
    pub group_finder: Option<crate::desktop::layout::GroupFinder>,
    pub group_name: String,
    pub group_target: Option<GroupTarget>,
    pub reading: Option<Box<super::Reading>>,
    pub adjusting: bool,
    pub focus_curve: bool,
    pub(super) placement: Option<PendingScan>,
    pub cropping: bool,
    pub history: Vec<Revision>,
    pub future: Vec<Revision>,
    pub removed: bool,
    pub scroll_to_page: bool,
    pub dragged: Option<usize>,
    pub(super) after_scan: bool,
}

impl Workspace {
    pub(in crate::desktop) fn changed(&mut self, ctx: &egui::Context) {
        if let Some(series) = &mut self.scanner.series {
            series.recount(self.document.pages());
        }
        self.dirty = true;
        self.clear_selection();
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
        self.export_views(true)
    }

    pub(in crate::desktop) fn export_views(&self, whole: bool) -> impl Iterator<Item = &Page> {
        let pages = if !self.edits.marked.is_empty() {
            &[][..]
        } else if whole {
            self.document.pages()
        } else {
            self.document
                .page()
                .map(std::slice::from_ref)
                .unwrap_or_default()
        };
        pages
            .iter()
            .chain(self.marked_pages())
            .flat_map(Page::output_views)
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
        self.turn_pages(
            if clockwise {
                PageTurn::Right
            } else {
                PageTurn::Left
            },
            ctx,
        );
    }

    pub(in crate::desktop) fn turn_pages(&mut self, turn: PageTurn, ctx: &egui::Context) {
        let Some(selection) = self.group_selection() else {
            return;
        };
        let before = self.document.clone();
        let count = match self.document.rotate_pages(&selection, turn) {
            Ok(count) => count,
            Err(error) => {
                self.status = Status::failure("Could not rotate the selected pages.", &error);
                return;
            }
        };
        self.remember(before);
        self.rotation_changed(ctx);
        let direction = match turn {
            PageTurn::Left => "left",
            PageTurn::Right => "right",
            PageTurn::Half => "by 180°",
        };
        self.status = Status::success(format!(
            "Rotated {} {direction}.",
            Status::quantity(count, "page")
        ));
    }

    pub(in crate::desktop) fn rotate_selected_backs(&mut self, ctx: &egui::Context) {
        let Some(selection) = self.group_selection() else {
            return;
        };
        let before = self.document.clone();
        let count = match self.document.rotate_backs(&selection) {
            Ok(0) => return,
            Ok(count) => count,
            Err(error) => {
                self.status = Status::failure("Could not rotate the selected backs.", &error);
                return;
            }
        };
        self.remember(before);
        self.rotation_changed(ctx);
        self.status = Status::success(format!(
            "Turned {} by 180°.",
            Status::quantity(count, "back")
        ));
    }

    fn rotation_changed(&mut self, ctx: &egui::Context) {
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
            .filter_map(|i| self.document.pages().get(i).map(|p| (i, p)))
            .flat_map(|(i, page)| {
                page.output_views()
                    .iter()
                    .cloned()
                    .map(move |page| (i, page))
            })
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
                let count = changes.len();
                let kept = changes.iter().filter(|(_, page)| page.is_some()).count();
                self.checkpoint();
                // Apply complete source groups from the end so earlier indices stay valid.
                for source in changes.chunk_by(|a, b| a.0 == b.0).rev() {
                    if let Some(number) = PageNumber::from_index(source[0].0) {
                        let pages = source.iter().filter_map(|(_, page)| page.clone()).collect();
                        self.document.replace_pages(number, pages);
                    }
                }
                self.changed(ctx);
                self.status = Status::success(format!(
                    "Processed {}. Kept {}.",
                    Status::quantity(count, "page"),
                    kept
                ));
                if after_scan {
                    let retained = changes.into_iter().filter_map(|(_, page)| page).collect();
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
        if !self.can_finish_series() {
            return;
        }
        let Some(series) = &mut self.scanner.series else {
            return;
        };
        if self.scanner.transfer.is_some() {
            series.finish_after_current();
            ctx.request_repaint();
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
            .flat_map(Page::output_views)
            .cloned()
            .collect();
        self.finish_series();
        self.auto_export(pages, profile, ctx);
    }
}
