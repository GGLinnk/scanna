use crate::desktop::Workspace;
use scanna::{Page, PageSelection};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum PrintScope {
    All,
    Selection,
    Current,
    Range,
    Group,
}

impl PrintScope {
    pub(in crate::desktop) fn initial(workspace: &Workspace) -> Self {
        if workspace.edits.marked.is_empty() {
            Self::All
        } else {
            Self::Selection
        }
    }

    // Resolve against the live document. An invalid scope must never expand to all pages.
    fn resolve(self, workspace: &Workspace) -> Result<PageSelection, String> {
        let pages = workspace.document.pages();
        if pages.is_empty() {
            return Err("The document is empty.".into());
        }
        match self {
            Self::All => PageSelection::all(pages),
            Self::Current => PageSelection::from_indices(workspace.document.selection()),
            Self::Selection if workspace.edits.marked.is_empty() => {
                return Err("Mark pages in the main window.".into());
            }
            Self::Selection => PageSelection::from_indices(workspace.edits.marked.iter().copied()),
            Self::Range if workspace.printer.range.trim().is_empty() => {
                return Err("Enter page numbers or ranges.".into());
            }
            Self::Range => workspace.printer.range.parse(),
            Self::Group => {
                let name = workspace
                    .printer
                    .group
                    .as_deref()
                    .ok_or("Choose a group.")?;
                return PageSelection::for_group(pages, name)
                    .ok_or_else(|| "Group unavailable. Choose another.".into());
            }
        }
        .map_err(|error| error.to_string())
    }

    pub(in crate::desktop) fn review(self, workspace: &Workspace) -> Result<usize, String> {
        let pages = workspace.document.pages();
        let selection = self.resolve(workspace)?;
        let indices = selection
            .indices(pages)
            .map_err(|error| error.to_string())?;
        Ok(indices.map(|i| pages[i].output_views().len()).sum())
    }

    pub(in crate::desktop) fn count(self, workspace: &Workspace) -> usize {
        self.review(workspace).unwrap_or_default()
    }

    pub(in crate::desktop) fn pages(self, workspace: &Workspace) -> Vec<Page> {
        let pages = workspace.document.pages();
        let Ok(selection) = self.resolve(workspace) else {
            return Vec::new();
        };
        match selection.indices(pages) {
            Ok(indices) => indices
                .flat_map(|i| pages[i].output_views())
                .cloned()
                .collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn print_counts_expand_only_the_sources_in_the_requested_scope() {
        let mut w = Workspace::empty();
        let page = Page::from_image(DynamicImage::new_luma8(9, 7), "Leaf".into()).unwrap();
        w.document.append(vec![page; 3]);
        w.document
            .page_mut()
            .unwrap()
            .set_areas(&Page::BOOK_SPREAD, scanna::AreaIndex(1))
            .unwrap();
        w.document.assign_group(&[0, 2], "Book");
        w.printer.group = Some("Book".into());
        w.printer.range = "1, 3".into();
        w.edits.marked = [0, 2].into();
        for scope in [PrintScope::Range, PrintScope::Group, PrintScope::Selection] {
            assert_eq!(scope.count(&w), 3);
            let views = scope.pages(&w);
            assert!(views.iter().all(|p| p.group() == Some("Book")));
            assert_eq!(
                views.iter().map(Page::dimensions).collect::<Vec<_>>(),
                [[5, 7], [4, 7], [9, 7]]
            );
        }
        assert_eq!(PrintScope::All.count(&w), 4);
        assert_eq!(PrintScope::Current.count(&w), 2);
        w.printer.range = "4".into();
        assert!(PrintScope::Range.review(&w).is_err());
        assert!(PrintScope::Range.pages(&w).is_empty());
    }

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

    #[test]
    fn print_group_tracks_the_name_through_edits_and_never_switches_groups() {
        let mut w = Workspace::empty();
        let pages = ["One", "Two", "Three", "Four"]
            .map(|name| Page::from_image(DynamicImage::new_luma8(8, 8), name.into()).unwrap());
        w.document.append(pages.into());
        w.document.assign_group(&[0, 3], "Café, Lyon");
        w.document.assign_group(&[1, 2], "café, Lyon");
        w.edits.marked = [1, 2].into();
        w.printer.visible = true;
        w.printer.scope = PrintScope::Group;
        w.printer.group = Some("Café, Lyon".into());
        assert_eq!(w.print_page_count(), Some(2));
        w.document.reorder(0, 3);
        let selected = w.printer.scope.pages(&w);
        assert_eq!(
            selected.iter().map(Page::name).collect::<Vec<_>>(),
            ["Four", "One"]
        );
        assert_eq!(w.edits.marked, [1, 2].into());
        w.document.assign_group(&[2, 3], "");
        assert_eq!(w.print_page_count(), Some(0));
        assert!(w.printer.scope.pages(&w).is_empty());
        assert_eq!(w.printer.group.as_deref(), Some("Café, Lyon"));
        assert_eq!(w.document.groups(), ["café, Lyon"]);
    }

    #[test]
    fn invalid_or_outdated_print_ranges_keep_the_marks_and_send_nothing() {
        let mut w = Workspace::empty();
        let pages = ["One", "Two", "Three", "Four"]
            .map(|name| Page::from_image(DynamicImage::new_luma8(8, 8), name.into()).unwrap());
        w.document.append(pages.into());
        w.edits.marked = [1].into();
        w.printer.visible = true;
        w.printer.scope = PrintScope::Range;
        for value in ["", "4-2", "0", "1, 5", "1,,2"] {
            w.printer.range = value.into();
            assert_eq!(w.print_page_count(), Some(0));
            assert!(w.printer.scope.pages(&w).is_empty());
        }
        w.printer.range = "4,1,3-4".into();
        assert_eq!(w.print_page_count(), Some(3));
        let selected = w.printer.scope.pages(&w);
        assert_eq!(
            selected.iter().map(Page::name).collect::<Vec<_>>(),
            ["One", "Three", "Four"]
        );
        w.document.select(3);
        w.document.remove();
        assert_eq!(w.print_page_count(), Some(0));
        assert!(w.printer.scope.pages(&w).is_empty());
        assert_eq!(w.edits.marked, [1].into());
    }
}
