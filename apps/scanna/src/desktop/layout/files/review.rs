//! An open destination can outlive a crop, selection or document edit.

use super::{FileMode, Page, Workspace};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Review {
    Current,
    Changed,
    Empty,
    NeedsFolder,
}

impl FileMode {
    fn source(&self) -> Option<(&[Page], bool)> {
        match self {
            Self::Export(format, pages, ..) => Some((pages, format.is_multipage())),
            Self::Batch(pages, profile, ..) => Some((
                pages,
                profile.format.is_multipage() || profile.batch.needs_folder(),
            )),
            _ => None,
        }
    }

    pub(super) fn tiff_pages(&mut self) -> Option<&mut [Page]> {
        use scanna::ExportFormat::Tiff;
        let pages = match self {
            Self::Export(Tiff, pages, None, _) => pages,
            Self::Batch(pages, profile, _, None)
                if profile.format == Tiff || profile.batch.copies.contains(&Tiff) =>
            {
                pages
            }
            _ => return None,
        };
        pages
            .iter()
            .any(|page| page.group().is_some())
            .then_some(pages)
    }

    pub(super) fn review(&self, workspace: &Workspace) -> Review {
        if let Self::Copies(draft) = self {
            return if draft.current(workspace) {
                Review::Current
            } else {
                Review::Changed
            };
        }
        let Some((saved, whole)) = self.source() else {
            return Review::Current;
        };
        let mut current = workspace.export_views(whole).peekable();
        if current.peek().is_none() {
            return Review::Empty;
        }
        if matches!(self, Self::Export(format, ..) if !format.is_multipage())
            && workspace.export_views(whole).nth(1).is_some()
        {
            return Review::NeedsFolder;
        }
        if saved
            .iter()
            .all(|page| current.next().is_some_and(|view| view.same_view(page)))
            && current.next().is_none()
        {
            Review::Current
        } else {
            Review::Changed
        }
    }

    pub(super) fn update_pages(&mut self, workspace: &Workspace) {
        if let Self::Copies(draft) = self {
            draft.refresh(workspace);
            return;
        }
        if let Some((_, whole)) = self.source()
            && self.review(workspace) == Review::Changed
            && let Self::Export(_, pages, ..) | Self::Batch(pages, ..) = self
        {
            *pages = workspace.export_views(whole).cloned().collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    use scanna::{AreaIndex, ExportFormat};

    #[test]
    fn destinations_follow_their_format_and_require_review_of_changed_pixels() {
        let ctx = egui::Context::default();
        let mut w = Workspace::empty();
        w.receive_test_scan(&ctx);
        w.receive_test_scan(&ctx);
        w.export_format = ExportFormat::Png;
        w.open_export(&ctx);
        let mut image = w.files.pop().unwrap().mode;
        assert!(image.review(&w) == Review::Current);
        assert_eq!(image.source().unwrap().0.len(), 1);
        w.export_format = ExportFormat::Pdf;
        w.open_export(&ctx);
        let mut pdf = w.files.pop().unwrap().mode;
        assert_eq!(pdf.source().unwrap().0.len(), 2);
        w.frame_book();
        assert!(image.review(&w) == Review::NeedsFolder);
        image.update_pages(&w);
        assert_eq!(image.source().unwrap().0.len(), 1);
        assert!(pdf.review(&w) == Review::Changed);
        pdf.update_pages(&w);
        assert_eq!(pdf.source().unwrap().0.len(), 3);
        assert!(pdf.review(&w) == Review::Current);
        w.document.page_mut().unwrap().select_area(AreaIndex(1));
        assert!(pdf.review(&w) == Review::Current);
        w.export_format = ExportFormat::Png;
        w.open_export(&ctx);
        let mut folder = w.files.pop().unwrap().mode;
        assert!(matches!(folder, FileMode::Batch(..)));
        assert_eq!(folder.source().unwrap().0.len(), 2);
        w.set_crop([0.75, 0., 1., 1.]);
        assert!(folder.review(&w) == Review::Changed);
        folder.update_pages(&w);
        assert_eq!(folder.source().unwrap().0[1].dimensions(), [20, 60]);
        w.select_all();
        assert!(folder.review(&w) == Review::Changed);
        folder.update_pages(&w);
        assert_eq!(folder.source().unwrap().0.len(), 3);
        w.remove(&ctx);
        assert!(folder.review(&w) == Review::Empty);
        assert!(pdf.review(&w) == Review::Empty);
    }
}
