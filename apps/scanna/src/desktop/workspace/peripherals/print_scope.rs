use crate::desktop::Workspace;
use scanna::Page;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum PrintScope {
    All,
    Selection,
    Current,
}

impl PrintScope {
    pub(in crate::desktop) fn initial(workspace: &Workspace) -> Self {
        if workspace.edits.marked.is_empty() {
            Self::All
        } else {
            Self::Selection
        }
    }

    pub(in crate::desktop) fn count(self, workspace: &Workspace) -> usize {
        match self {
            Self::All => workspace.document.pages().len(),
            Self::Selection => workspace.edits.marked.len(),
            Self::Current => usize::from(workspace.document.page().is_some()),
        }
    }

    // An emptied selection must never silently become the complete document.
    pub(in crate::desktop) fn pages(self, workspace: &Workspace) -> Vec<Page> {
        match self {
            Self::All => workspace.document.pages().to_vec(),
            Self::Selection => workspace
                .edits
                .marked
                .iter()
                .filter_map(|&index| workspace.document.pages().get(index).cloned())
                .collect(),
            Self::Current => workspace.document.page().cloned().into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn print_scope_is_explicit_when_marks_change_in_another_window() {
        let mut workspace = Workspace::empty();
        let pages = ["North", "South", "West"]
            .map(|name| Page::from_image(DynamicImage::new_rgb8(48, 32), name.into()).unwrap());
        workspace.document.append(pages.into());
        workspace.select(1, &eframe::egui::Context::default());
        assert_eq!(PrintScope::initial(&workspace).count(&workspace), 3);
        workspace.edits.marked = [0, 2].into();
        let scope = PrintScope::initial(&workspace);
        assert!(scope == PrintScope::Selection);
        assert_eq!(scope.count(&workspace), 2);
        let selection = scope.pages(&workspace);
        assert_eq!(
            selection.iter().map(Page::name).collect::<Vec<_>>(),
            ["North", "West"]
        );
        assert_eq!(PrintScope::Current.pages(&workspace)[0].name(), "South");
        assert_eq!(PrintScope::All.pages(&workspace).len(), 3);
        workspace.edits.marked.clear();
        assert_eq!(scope.count(&workspace), 0);
        assert!(scope.pages(&workspace).is_empty());
    }
}
