//! Reopen shared classifications without granting permission to publish them again.

use image::DynamicImage;
use scanna::{AreaIndex, Document, ExportFormat, ImportBatch, Page, PageSelection};
use std::io::Cursor;
use tiff::{
    decoder::Decoder,
    encoder::{TiffEncoder, colortype},
    tags::Tag,
};

const GROUP: &str = "Café, Lyon / 東京 + 100% & a=b";

fn page() -> Page {
    Page::from_image(DynamicImage::new_luma8(18, 8), "private-path".into()).unwrap()
}

#[test]
fn the_writer_requires_a_choice_for_each_export_and_each_new_group() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("page.tiff");
    let mut original = page();
    original.set_group(GROUP);
    let mut saved = original.clone();
    saved.include_group_in_tiff(true);
    assert_eq!(saved.tiff_group(), Some(GROUP));
    assert_eq!(original.tiff_group(), None);
    ExportFormat::Tiff
        .write_new(std::slice::from_ref(&saved), &file)
        .unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let mut decoder = Decoder::new(Cursor::new(&bytes)).unwrap();
    let label = decoder.get_tag_ascii_string(Tag::ImageDescription).unwrap();
    assert_eq!(
        label,
        "ScannaGroup=Caf%C3%A9%2C+Lyon+%2F+%E6%9D%B1%E4%BA%AC+%2B+100%25+%26+a%3Db"
    );
    let from_bytes = Page::from_encoded(&bytes, "New page".into()).unwrap();
    let mut batch = ImportBatch::from_paths(vec![file.clone()]);
    assert!(batch.failures.is_empty());
    let reopened = batch.pages.pop().unwrap();
    for current in [&from_bytes, &reopened] {
        assert_eq!(current.group(), Some(GROUP));
        assert_eq!(current.tiff_group(), None);
        assert!(current.render().unwrap() == original.render().unwrap());
    }
    saved.set_group("Other");
    assert_eq!(saved.tiff_group(), None);
    for current in [original, reopened, saved] {
        ExportFormat::Tiff.write(&[current], &file).unwrap();
        let data = std::fs::read(&file).unwrap();
        let mut decoder = Decoder::new(Cursor::new(&data)).unwrap();
        assert!(
            decoder
                .image_ifd()
                .find_entry(Tag::ImageDescription)
                .is_none()
        );
        assert_eq!(
            Page::from_encoded(&data, "Private".into()).unwrap().group(),
            None
        );
    }
}

#[test]
fn each_output_area_keeps_its_group_in_order_across_multiple_directories() {
    let mut first = page();
    first.set_group(GROUP);
    first.set_areas(&Page::BOOK_SPREAD, AreaIndex(1)).unwrap();
    first.include_group_in_tiff(true);
    let mut mixed = first.clone();
    mixed.set_group("Second");
    mixed.include_group_in_tiff(true);
    mixed.rotate(true);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("book.tiff");
    ExportFormat::Tiff
        .write_new(&[first, page(), mixed], &file)
        .unwrap();
    let batch = ImportBatch::from_paths(vec![file]);
    assert!(batch.failures.is_empty());
    let mut document = Document::default();
    document.append(batch.pages);
    assert_eq!(document.group_counts(), [(GROUP, 2), ("Second", 2)]);
    let pages = document.pages();
    assert_eq!(pages.len(), 5);
    assert_eq!(pages[2].group(), None);
    assert_eq!(pages[1].dimensions(), [9, 8]);
    assert_eq!(pages[3].dimensions(), [8, 9]);
    assert!(pages.iter().all(|p| p.tiff_group().is_none()));
    let matches = PageSelection::for_group(pages, "Second").unwrap();
    assert!(matches.indices(pages).unwrap().eq([3, 4]));
}

#[test]
fn unrelated_or_malformed_descriptions_leave_readable_pages_ungrouped() {
    for label in [
        "Ordinary title",
        "ScannaGroup=",
        "ScannaGroup=%FF",
        "ScannaGroup=%ZZ",
        "ScannaGroup=One&other=value",
        "ScannaGroup=+Padded",
        "ScannaGroup=One&ScannaGroup=Two",
    ] {
        let mut data = Cursor::new(Vec::new());
        let mut encoder = TiffEncoder::new(&mut data).unwrap();
        let mut image = encoder.new_image::<colortype::Gray8>(8, 8).unwrap();
        image
            .encoder()
            .write_tag(Tag::ImageDescription, label)
            .unwrap();
        image.write_data(&[40; 64]).unwrap();
        let current = Page::from_encoded(data.get_ref(), "Source".into()).unwrap();
        assert_eq!(current.group(), None, "{label}");
        assert_eq!(current.render().unwrap().to_luma8().as_raw(), &[40; 64]);
    }
}

#[test]
fn an_unreadable_group_length_cannot_replace_the_destination() {
    let mut current = page();
    let count = tiff::decoder::Limits::default().ifd_value_size;
    current.set_group(&"+".repeat(count / 2));
    current.include_group_in_tiff(true);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("original.tiff");
    std::fs::write(&file, b"preserve").unwrap();
    let result = ExportFormat::Tiff.write(&[current], &file);
    assert!(matches!(
        result,
        Err(scanna::DocumentError::EncodeTiff(
            tiff::TiffError::LimitsExceeded
        ))
    ));
    assert_eq!(std::fs::read(&file).unwrap(), b"preserve");
}
