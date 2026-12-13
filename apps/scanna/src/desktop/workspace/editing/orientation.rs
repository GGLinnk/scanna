//! Describe the current page or marks, ignoring squares when the selection has a direction.

use super::{Status, Workspace};
use eframe::egui;
use scanna::PageOrientation;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum SelectionOrientation {
    Square,
    Uniform(PageOrientation),
    Mixed,
}

impl SelectionOrientation {
    pub(in crate::desktop) fn can_turn_to(self, target: PageOrientation) -> bool {
        match self {
            Self::Square => false,
            Self::Uniform(current) => target != current,
            Self::Mixed => true,
        }
    }
}

impl Workspace {
    pub(in crate::desktop) fn selected_orientation(&self) -> SelectionOrientation {
        let current = self
            .document
            .page()
            .filter(|_| self.edits.marked.is_empty());
        let mut directions = current
            .into_iter()
            .chain(self.marked_pages())
            .filter_map(scanna::Page::orientation);
        let Some(first) = directions.next() else {
            return SelectionOrientation::Square;
        };
        if directions.any(|direction| direction != first) {
            SelectionOrientation::Mixed
        } else {
            SelectionOrientation::Uniform(first)
        }
    }

    pub(in crate::desktop) fn orient_pages(
        &mut self,
        target: PageOrientation,
        ctx: &egui::Context,
    ) {
        let Some(selection) = self.group_selection().filter(|_| self.worker.is_none()) else {
            return;
        };
        let before = self.document.clone();
        let count = match self.document.orient_pages(&selection, target) {
            Ok(0) => return,
            Ok(count) => count,
            Err(error) => {
                self.status = Status::failure("Could not orient the selected pages.", &error);
                return;
            }
        };
        self.remember(before);
        self.rotation_changed(ctx);
        self.status = Status::success(format!(
            "Turned {} to {}.",
            Status::quantity(count, "page"),
            target.label().to_lowercase()
        ));
    }
}
