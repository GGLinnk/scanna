use super::{Status, Workspace};
use eframe::egui;
use scanna::{PageMove, PageSelection};

impl Workspace {
    pub(in crate::desktop) fn can_move(&self, movement: PageMove) -> bool {
        self.movable_selection(None, movement).is_some()
    }

    pub(in crate::desktop) fn movable_selection(
        &self,
        dragged: Option<usize>,
        movement: PageMove,
    ) -> Option<PageSelection> {
        if self.worker.is_some() {
            return None;
        }
        let choice = match dragged {
            Some(index) if !self.edits.marked.contains(&index) => {
                PageSelection::from_indices([index]).ok()?
            }
            _ => self.group_selection()?,
        };
        choice
            .can_move(self.document.pages(), movement)
            .then_some(choice)
    }

    pub(in crate::desktop) fn move_selected(&mut self, movement: PageMove, ctx: &egui::Context) {
        self.move_pages(None, movement, ctx);
    }

    pub(in crate::desktop) fn move_pages(
        &mut self,
        dragged: Option<usize>,
        movement: PageMove,
        ctx: &egui::Context,
    ) {
        let Some(choice) = self.movable_selection(dragged, movement) else {
            return;
        };
        let single = dragged.filter(|index| !self.edits.marked.contains(index));
        let mut candidate = self.document.clone();
        if let Some(index) = single {
            candidate.select(index);
        }
        let Ok(Some(destination)) = candidate.move_pages(&choice, movement) else {
            return;
        };
        let Ok(indices) = destination.indices(candidate.pages()) else {
            return;
        };
        let marked = single.is_none() && !self.edits.marked.is_empty();
        let positions: std::collections::BTreeSet<_> = indices.collect();
        let message = if positions.len() == 1 {
            format!("Moved to page {destination}.")
        } else {
            format!("Selection moved to pages {destination}.")
        };
        let focus_changed = single.is_some() && self.document.selection() != single;
        let original = std::mem::replace(&mut self.document, candidate);
        self.remember(original);
        if focus_changed {
            self.changed(ctx);
        } else {
            self.dirty = true;
            self.edits.scroll_to_page = true;
        }
        self.edits.range_anchor = None;
        self.edits.marked = if marked {
            positions
        } else {
            Default::default()
        };
        self.status = Status::success(message);
    }
}
