//! Exercise numbered areas in full-image coordinates before and after a turn.

use image::{Rgb, RgbImage};
use scanna::{DocumentError, Page, PaperFormat};

#[test]
fn turns_preserve_each_areas_source_pixels_and_properties_in_reading_order() {
    let source = RgbImage::from_fn(81, 65, |x, y| Rgb([x as u8, y as u8, 41]));
    let mut page = Page::from_image(source.into(), "Book".into()).unwrap();
    page.set_group("Travel");
    page.set_paper_format(PaperFormat::Custom {
        width_mm: 120.,
        height_mm: 84.,
    });
    page.set_dpi(Some([150., 300.]));
    page.set_crop([0.25, 0.1, 0.75, 0.85]);
    for _ in 0..4 {
        for clockwise in [true, false] {
            let mut rotated = page.clone();
            rotated.rotate(clockwise);
            let mut regions = Page::BOOK_SPREAD.to_vec();
            regions.extend([[0.5, 0.5, 0.501, 0.501], [0.11, 0.15, 0.7, 0.95]]);
            let mut before = page.regions(&regions).unwrap();
            let moved = page.rotated_regions(&regions, clockwise).unwrap();
            let after = rotated.regions(&moved).unwrap();
            assert_eq!(after.len(), regions.len());
            for (original, current) in before.iter_mut().zip(after) {
                original.rotate(clockwise);
                assert!(original.same_view(&current));
                assert_eq!(original.name(), current.name());
                assert_eq!(original.render().unwrap(), current.render().unwrap());
            }
        }
        page.rotate(true);
    }
}

#[test]
fn a_bad_area_rejects_the_whole_turn() {
    let page = Page::from_image(RgbImage::new(9, 7).into(), "Book".into()).unwrap();
    let before = page.clone();
    for areas in [
        Vec::new(),
        vec![Page::BOOK_SPREAD[0], [0., 0., 1., 1.01]],
        vec![[0., 0., f32::NAN, 1.]],
        vec![[0.2, 0., 0.2, 1.]],
    ] {
        assert!(matches!(
            page.rotated_regions(&areas, true),
            Err(DocumentError::InvalidPreviewRegion)
        ));
        assert!(before.same_view(&page));
    }
}
