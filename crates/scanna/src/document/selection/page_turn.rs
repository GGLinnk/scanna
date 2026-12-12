//! Manual orientation changes keep the same source pixels and sheet identity.

use super::{PageSelection, PageSelectionError};
use crate::Page;

/// A manual rotation relative to the page as displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTurn {
    /// A counterclockwise quarter-turn.
    Left,
    /// A clockwise quarter-turn.
    Right,
    /// A half-turn in either direction.
    Half,
}

impl PageTurn {
    /// Turns a page and its numbered areas, preserving its sheet identity.
    pub fn apply(self, page: &mut Page) {
        match self {
            Self::Left => page.rotate(false),
            Self::Right => page.rotate(true),
            Self::Half => page.rotate_half_turn(),
        }
    }
}

impl PageSelection {
    /// Turns every selected page once, in place, including its numbered areas.
    ///
    /// Manual turns take precedence over automatic text orientation.
    /// The result counts source pages, independent of how many areas each produces.
    ///
    /// # Errors
    ///
    /// An empty input or a missing selected page leaves the entire selection unchanged.
    pub fn rotate_pages(
        &self,
        pages: &mut [Page],
        turn: PageTurn,
    ) -> Result<usize, PageSelectionError> {
        let mut count = 0;
        for index in self.indices(pages)? {
            turn.apply(&mut pages[index]);
            count += 1;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AreaIndex, Document, PaperFormat, SheetSide};

    #[test]
    fn selected_turns_keep_focus_physical_scale_and_numbered_areas() {
        let image = image::GrayImage::from_fn(11, 6, |x, y| image::Luma([(x + y * 11) as u8]));
        let mut original = Page::from_image(image.into(), "Scan".into()).unwrap();
        original.set_group("Forms");
        original.set_sheet_side(SheetSide::Back);
        original.set_dpi(Some([300., 600.]));
        original.set_paper_format(PaperFormat::Custom {
            width_mm: 120.,
            height_mm: 84.,
        });
        original
            .set_areas(&Page::BOOK_SPREAD, AreaIndex(1))
            .unwrap();
        for turn in [PageTurn::Left, PageTurn::Right, PageTurn::Half] {
            let mut document = Document::default();
            document.append(vec![original.clone(); 4]);
            document.select(2);
            let targets = "4,2,2".parse().unwrap();
            assert_eq!(document.rotate_pages(&targets, turn), Ok(2));
            assert_eq!(document.selection(), Some(2));
            for (index, page) in document.pages().iter().enumerate() {
                if index == 0 || index == 2 {
                    assert!(original.same_view(page));
                    assert!(!page.rotation_locked);
                    continue;
                }
                assert_eq!(page.areas().1, AreaIndex(1));
                assert_eq!(page.output_views().len(), 2);
                for (before, after) in original.output_views().iter().zip(page.output_views()) {
                    assert!(after.rotation_locked);
                    assert_eq!(after.group(), Some("Forms"));
                    assert_eq!(after.sheet_side(), Some(SheetSide::Back));
                    let image = before.render().unwrap();
                    let expected = match turn {
                        PageTurn::Left => image.rotate270(),
                        PageTurn::Right => image.rotate90(),
                        PageTurn::Half => image.rotate180(),
                    };
                    assert_eq!(after.render().unwrap(), expected);
                    let half = turn == PageTurn::Half;
                    assert_eq!(
                        after.dpi(),
                        Some(if half { [300., 600.] } else { [600., 300.] })
                    );
                    assert_eq!(
                        after.paper_format().millimeters(),
                        Some(if half { [120., 84.] } else { [84., 120.] })
                    );
                }
            }
        }
    }

    #[test]
    fn a_missing_last_page_prevents_every_rotation() {
        let page = Page::from_image(image::DynamicImage::new_rgb8(7, 9), "Cover".into()).unwrap();
        let selection: PageSelection = "1,3".parse().unwrap();
        let mut pages = [page.clone(), page.clone()];
        assert_eq!(
            selection.rotate_pages(&mut pages, PageTurn::Half),
            Err(PageSelectionError::OutOfBounds { count: 2 })
        );
        assert!(
            pages
                .iter()
                .all(|p| page.same_view(p) && !p.rotation_locked)
        );
        assert_eq!(
            selection.rotate_pages(&mut [], PageTurn::Left),
            Err(PageSelectionError::EmptyDocument)
        );
    }
}
