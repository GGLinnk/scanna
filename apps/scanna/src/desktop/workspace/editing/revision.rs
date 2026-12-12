use super::{Document, Workspace};
use eframe::egui;
use std::collections::BTreeSet;

pub(in crate::desktop) struct Revision {
    document: Document,
    marked: BTreeSet<usize>,
    range_anchor: Option<usize>,
    page_regions: Vec<[f32; 4]>,
    page_region: usize,
    areas_only: bool,
}

impl Workspace {
    pub(in crate::desktop) fn checkpoint(&mut self) {
        self.remember(self.document.clone());
    }

    pub(in crate::desktop) fn checkpoint_areas(&mut self) {
        self.remember_change(self.document.clone(), true);
    }

    pub(super) fn remember(&mut self, document: Document) {
        self.remember_change(document, false);
    }

    fn remember_change(&mut self, document: Document, areas_only: bool) {
        self.edits.history.push(Revision {
            areas_only,
            document,
            marked: self.edits.marked.clone(),
            page_regions: self.edits.page_regions.clone(),
            page_region: self.edits.page_region,
            range_anchor: self.edits.range_anchor,
        });
        self.edits.future.clear();
        self.edits.removed = false;
        self.thumbnails.clear();
    }

    fn restore_revision(&mut self, revision: Revision, ctx: &egui::Context) -> Revision {
        let dirty = self.dirty;
        let saved = Revision {
            areas_only: revision.areas_only,
            document: std::mem::replace(&mut self.document, revision.document),
            marked: std::mem::take(&mut self.edits.marked),
            page_regions: std::mem::take(&mut self.edits.page_regions),
            page_region: self.edits.page_region,
            range_anchor: self.edits.range_anchor,
        };
        self.edits.removed = false;
        self.changed(ctx);
        if revision.areas_only {
            self.dirty = dirty;
        }
        self.edits.marked = revision.marked;
        self.edits.range_anchor = revision.range_anchor;
        self.edits.page_regions = revision.page_regions;
        self.edits.page_region = revision.page_region;
        self.edits.cropping = false;
        saved
    }

    pub(in crate::desktop) fn undo(&mut self, ctx: &egui::Context) {
        if let Some(previous) = self.edits.history.pop() {
            let next = self.restore_revision(previous, ctx);
            self.edits.future.push(next);
            self.status = super::Status::message("Change undone.");
        }
    }

    pub(in crate::desktop) fn redo(&mut self, ctx: &egui::Context) {
        if let Some(next) = self.edits.future.pop() {
            let previous = self.restore_revision(next, ctx);
            self.edits.history.push(previous);
            self.status = super::Status::message("Change restored.");
        }
    }
}
