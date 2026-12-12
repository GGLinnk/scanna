//! Exercise the print content independently of queue discovery and driver settings.

use image::{DynamicImage, Rgb, RgbImage};
use scanna::{AreaIndex, Orientation, Page, PageNumber, PageSelection, PrintPreview, PrintRequest};

fn book() -> Page {
    let source = RgbImage::from_fn(2001, 21, |x, _| {
        if x < 1001 {
            Rgb([255, 0, 0])
        } else {
            Rgb([0, 0, 255])
        }
    });
    let mut page = Page::from_image(DynamicImage::ImageRgb8(source), "Book".into()).unwrap();
    page.set_areas(&Page::BOOK_SPREAD, AreaIndex(1)).unwrap();
    page
}

#[test]
fn print_views_track_the_source_and_area_in_document_order() {
    let mut page = book();
    page.rotate(true);
    let mut single = page.clone();
    single.set_areas(&[], AreaIndex(0)).unwrap();
    let pages = [single.clone(), single, page];
    let choice: PageSelection = "3,1,3".parse().unwrap();
    let preview = PrintPreview::select(&pages, &choice).unwrap();
    let entries = preview.views();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].source, PageNumber::new(1).unwrap());
    assert_eq!(entries[0].area, None);
    assert_eq!(entries[1].source, PageNumber::new(3).unwrap());
    assert_eq!(entries[1].area, Some(AreaIndex(0)));
    assert_eq!(entries[2].area, Some(AreaIndex(1)));
    assert_eq!(entries[1].page.dimensions(), [21, 1001]);
    assert_eq!(entries[2].page.dimensions(), [21, 1000]);
    assert_eq!(pages[2].areas().1, AreaIndex(1));
    assert!(PrintPreview::select(&pages[..2], &choice).is_err());
    assert!(PrintPreview::all(&[]).is_err());
}

#[test]
fn downsizing_never_samples_pixels_from_the_other_half_of_the_book() {
    let page = book();
    for (index, color) in [[255, 0, 0, 255], [0, 0, 255, 255]].into_iter().enumerate() {
        let view = &page.output_views()[index];
        let image = view.output_preview(319).unwrap();
        assert_eq!(image.width(), 319);
        assert!(image.pixels().all(|pixel| pixel.0 == color));
        assert!(view.output_preview(0).is_err());
    }
}

#[test]
fn the_only_column_inside_the_crop_survives_preview_and_rotation() {
    let source = RgbImage::from_fn(2001, 21, |x, _| {
        if x == 1000 {
            Rgb([255, 0, 0])
        } else {
            Rgb([0, 0, 255])
        }
    });
    let mut page = Page::from_image(DynamicImage::ImageRgb8(source), "Column".into()).unwrap();
    let area = [1000. / 2001., 0., 1001. / 2001., 1.];
    page.set_areas(&[area], AreaIndex(0)).unwrap();
    for size in [(1, 21), (21, 1), (1, 21), (21, 1)] {
        let view = page.active_view();
        let image = view.output_preview(319).unwrap();
        assert_eq!(image.dimensions(), size);
        assert!(image.pixels().all(|pixel| pixel.0 == [255, 0, 0, 255]));
        page.rotate(true);
    }
}

#[test]
fn previewing_a_job_never_requires_a_queue_or_includes_extra_copies() {
    let root = tempfile::tempdir().unwrap();
    let request = PrintRequest {
        printer: String::new(),
        pages: vec![book()],
        copies: 4,
        orientation: Orientation::Landscape,
    };
    let preview = request.preview().unwrap();
    assert_eq!(preview.views().len(), 2);
    let path = root.path().join("proof.pdf");
    preview.write_pdf(&path, None).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 2);
    for (index, width) in [(1, 1001), (2, 1000)] {
        let image = &pdf.get_page_images(pages[&index]).unwrap()[0];
        assert_eq!((image.width, image.height), (width, 21));
    }
    assert!(preview.write_pdf(&path, None).is_err());
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}
