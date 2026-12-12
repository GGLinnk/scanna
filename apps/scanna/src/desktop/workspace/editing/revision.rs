use super::{Document, Workspace};
use eframe::egui;
use std::collections::BTreeSet;

pub(in crate::desktop) struct Revision {
    document: Document,
    marked: BTreeSet<usize>,
    range_anchor: Option<usize>,
}

impl Workspace {
    pub(in crate::desktop) fn checkpoint(&mut self) {
        self.remember(self.document.clone());
    }

    pub(in crate::desktop::workspace) fn remember(&mut self, document: Document) {
        self.edits.history.push(Revision {
            document,
            marked: self.edits.marked.clone(),
            range_anchor: self.edits.range_anchor,
        });
        self.edits.future.clear();
        self.edits.removed = false;
        self.thumbnails.clear();
    }

    fn restore_revision(&mut self, revision: Revision, ctx: &egui::Context) -> Revision {
        let saved = Revision {
            document: std::mem::replace(&mut self.document, revision.document),
            marked: std::mem::take(&mut self.edits.marked),
            range_anchor: self.edits.range_anchor,
        };
        self.edits.removed = false;
        self.changed(ctx);
        self.edits.marked = revision.marked;
        self.edits.range_anchor = revision.range_anchor;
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
