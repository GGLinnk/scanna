//! Resolve sheet orientation from physical dimensions, including non-square pixels.

use crate::{Page, PaperFormat};

/// The requested shape of a page in its current reading direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageOrientation {
    /// The top edge is shorter than the side edge.
    Portrait,
    /// The top edge is longer than the side edge.
    Landscape,
}

impl PageOrientation {
    /// Returns the orientation name used in the page preview.
    pub fn label(self) -> &'static str {
        match self {
            Self::Portrait => "Portrait",
            Self::Landscape => "Landscape",
        }
    }
}

impl Page {
    /// Returns the physical orientation of the active crop or custom sheet.
    ///
    /// Standard paper sizes follow the image aspect after applying both DPI values.
    /// A square has no preferred direction and returns `None`.
    pub fn orientation(&self) -> Option<PageOrientation> {
        let view = self.active_view();
        let [width, height] = match view.paper_format() {
            PaperFormat::Custom {
                width_mm,
                height_mm,
            } => [f64::from(width_mm), f64::from(height_mm)],
            _ => super::super::paper::image_inches(view.dimensions(), view.dpi()),
        };
        if width < height {
            Some(PageOrientation::Portrait)
        } else if width > height {
            Some(PageOrientation::Landscape)
        } else {
            None
        }
    }

    /// Turns a mismatched page by a quarter turn and reports whether it changed.
    ///
    /// The active area determines the direction for all areas on one source.
    /// Choosing the previous direction restores the previous pixels, including a manual half turn.
    /// A matching or square page keeps its pixels and automatic orientation settings.
    pub fn set_orientation(&mut self, target: PageOrientation) -> bool {
        if self.orientation().is_some_and(|current| current != target) {
            // Pair 0 with 90 degrees and 180 with 270 so two changes never invert the text.
            self.rotate(self.quarter_turns.is_multiple_of(2));
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AreaIndex, Document, SheetSide};
    use PageOrientation::{Landscape, Portrait};

    fn sheet(width: u32, height: u32) -> Page {
        let image =
            image::GrayImage::from_fn(width, height, |x, y| image::Luma([(x + width * y) as u8]));
        Page::from_image(image.into(), "Sheet".into()).unwrap()
    }

    #[test]
    fn switching_back_restores_both_crops_from_every_starting_turn() {
        let mut page = sheet(16, 10);
        page.set_dpi(Some([150., 300.]));
        page.set_areas(&[[0., 0., 0.75, 0.5], [0.75, 0., 1., 1.]], AreaIndex(1))
            .unwrap();
        for _ in 0..super::super::MAX_QUARTER_TURNS {
            let before = page.clone();
            let start = page.orientation().unwrap();
            let other = if start == Portrait {
                Landscape
            } else {
                Portrait
            };
            assert!(page.set_orientation(other));
            assert_eq!(page.orientation(), Some(other));
            assert!(!page.set_orientation(other));
            assert!(page.set_orientation(start));
            assert!(page.same_view(&before));
            assert_eq!(page.areas(), before.areas());
            for (original, restored) in before.output_views().iter().zip(page.output_views()) {
                assert_eq!(original.render().unwrap(), restored.render().unwrap());
            }
            page.rotate(true);
        }
    }

    #[test]
    fn physical_orientation_uses_both_resolutions_and_the_custom_sheet() {
        let mut page = sheet(12, 9);
        page.set_dpi(Some([600., 300.]));
        assert_eq!(page.orientation(), Some(Portrait));
        page.set_paper_format(PaperFormat::Letter);
        assert!(!page.set_orientation(Portrait));
        assert!(page.set_orientation(Landscape));
        assert_eq!(page.dpi(), Some([300., 600.]));
        assert_eq!(page.dimensions(), [9, 12]);
        let [w, h] = page
            .paper_format()
            .pdf_points(page.dimensions(), page.dpi());
        assert!(w > h);
        let custom = PaperFormat::Custom {
            width_mm: 100.,
            height_mm: 140.,
        };
        page.set_paper_format(custom);
        assert_eq!(page.orientation(), Some(Portrait));
        assert!(page.set_orientation(Landscape));
        assert_eq!(page.paper_format(), custom.rotated());
        assert!(!page.set_orientation(Landscape));
        let mut square = sheet(12, 6);
        square.set_dpi(Some([600., 300.]));
        assert_eq!(square.orientation(), None);
        assert!(!square.set_orientation(Landscape));
        assert!(!square.set_orientation(Portrait));
        assert!(!square.rotation_locked);
    }

    #[test]
    fn a_mixed_selection_changes_only_mismatches_and_keeps_each_area_in_order() {
        let mut spread = sheet(16, 10);
        spread
            .set_areas(&[[0., 0., 0.75, 0.5], [0.75, 0., 1., 1.]], AreaIndex(1))
            .unwrap();
        spread.set_group("Forms");
        spread.set_sheet_side(SheetSide::Back);
        assert_eq!(spread.orientation(), Some(Portrait));
        let mut document = Document::default();
        document.append(vec![
            sheet(5, 6),
            spread.clone(),
            sheet(8, 8),
            sheet(9, 5),
            sheet(3, 5),
        ]);
        document.select(3);
        let before = document.clone();
        let selection = "1-4,2".parse().unwrap();
        assert!(
            document
                .orient_pages(&"1,6".parse().unwrap(), Landscape)
                .is_err()
        );
        assert!(
            document
                .pages()
                .iter()
                .zip(before.pages())
                .all(|(p, q)| p.same_view(q))
        );
        assert_eq!(document.orient_pages(&selection, Landscape), Ok(2));
        assert_eq!(document.orient_pages(&selection, Landscape), Ok(0));
        assert_eq!(document.selection(), Some(3));
        for index in [2, 3, 4] {
            assert!(document.pages()[index].same_view(&before.pages()[index]));
            assert!(!document.pages()[index].rotation_locked);
        }
        let rotated = &document.pages()[1];
        assert_eq!(rotated.areas().1, AreaIndex(1));
        assert_eq!(rotated.orientation(), Some(Landscape));
        assert_eq!(rotated.output_views().len(), 2);
        for (original, turned) in spread.output_views().iter().zip(rotated.output_views()) {
            assert!(turned.rotation_locked);
            assert_eq!(turned.sheet_side(), Some(SheetSide::Back));
            assert_eq!(turned.group(), Some("Forms"));
            assert_eq!(
                turned.render().unwrap(),
                original.render().unwrap().rotate90()
            );
        }
    }
}
