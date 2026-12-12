use std::{
    io::Write,
    path::{Path, PathBuf},
};

use image::{GenericImageView, Rgb, RgbImage, Rgba, RgbaImage};

use super::{Document, DocumentError, ExportFormat, ImportBatch, Page, PaperFormat};

fn image_at(folder: &Path, name: &str, width: u32, height: u32, color: [u8; 3]) -> PathBuf {
    let path = folder.join(name);
    RgbImage::from_pixel(width, height, Rgb(color))
        .save(&path)
        .unwrap();
    path
}

#[test]
fn import_reports_corrupt_files_and_keeps_good_pages_in_order() {
    let folder = tempfile::tempdir().unwrap();
    let first = image_at(folder.path(), "First.png", 12, 21, [0, 0, 0]);
    let second = image_at(folder.path(), "Second.png", 16, 8, [255, 255, 255]);
    let broken = folder.path().join("Broken.png");
    std::fs::write(&broken, b"not an image").unwrap();

    let batch = ImportBatch::from_paths(vec![first, broken.clone(), second]);

    let names = batch.pages.iter().map(Page::name).collect::<Vec<_>>();
    assert_eq!(names, ["First.png", "Second.png"]);
    assert_eq!(batch.failures.len(), 1);
    assert_eq!(batch.failures[0].0, broken);
    assert!(matches!(batch.failures[0].1, DocumentError::Decode(_)));
}

#[test]
fn selection_tracks_reorder_removal_and_restore() {
    let folder = tempfile::tempdir().unwrap();
    let first = image_at(folder.path(), "One.png", 12, 21, [0, 0, 0]);
    let second = image_at(folder.path(), "Two.png", 16, 8, [255, 255, 255]);
    let mut document = Document::default();
    document.append(ImportBatch::from_paths(vec![first, second]).pages);

    document.move_page(-1);
    assert_eq!(document.selection(), Some(0));
    document.select(1);
    document.move_page(-1);
    assert_eq!(document.selection(), Some(0));
    assert_eq!(document.page().unwrap().name(), "Two.png");
    assert_eq!(document.pages()[1].name(), "One.png");

    let (index, removed) = document.remove().unwrap();
    assert_eq!(document.page().unwrap().name(), "One.png");
    document.restore(index, removed);
    assert_eq!(document.page().unwrap().name(), "Two.png");
    document.remove();
    document.remove();
    assert_eq!(document.selection(), None);
    assert!(document.remove().is_none());
}

#[test]
fn export_keeps_the_snapshot_and_matches_preview_rotation() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("Original.png");
    let output = folder.path().join("Rotated.png");
    let mut image = RgbaImage::from_pixel(19, 13, Rgba([255, 255, 255, 255]));
    image.put_pixel(0, 0, Rgba([10, 70, 30, 180]));
    image.save(&source).unwrap();
    let mut page = ImportBatch::from_paths(vec![source.clone()])
        .pages
        .remove(0);
    std::fs::remove_file(source).unwrap();

    page.rotate(true);
    assert_eq!(page.dimensions(), [13, 19]);
    assert_eq!(*page.preview().get_pixel(12, 0), Rgba([10, 70, 30, 180]));
    ExportFormat::Png
        .write(std::slice::from_ref(&page), &output)
        .unwrap();

    let decoded = image::open(output).unwrap();
    assert_eq!(decoded.dimensions(), (13, 19));
    assert_eq!(decoded.get_pixel(12, 0), Rgba([10, 70, 30, 180]));
    page.rotate(false);
    assert_eq!(page.dimensions(), [19, 13]);
}

#[test]
fn import_expands_multipage_tiff_in_order() {
    use tiff::encoder::{TiffEncoder, colortype};

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Batch.tif");
    let mut encoder = TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap();
    encoder
        .write_image::<colortype::Gray8>(3, 2, &[33; 6])
        .unwrap();
    encoder
        .write_image::<colortype::RGB8>(2, 1, &[200, 0, 0, 0, 100, 0])
        .unwrap();
    drop(encoder);

    let batch = ImportBatch::from_paths(vec![path]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages.len(), 2);
    assert_eq!(batch.pages[0].name(), "Batch.tif [1]");
    assert_eq!(batch.pages[0].dimensions(), [3, 2]);
    assert_eq!(batch.pages[1].dimensions(), [2, 1]);
    assert_eq!(
        *batch.pages[1].preview().get_pixel(0, 0),
        Rgba([200, 0, 0, 255])
    );
}

#[test]
fn pdf_exports_all_pages_with_the_correct_orientation_and_replaces_the_destination() {
    let folder = tempfile::tempdir().unwrap();
    let portrait = image_at(folder.path(), "Portrait.png", 9, 15, [0, 0, 0]);
    let landscape = image_at(folder.path(), "Landscape.png", 15, 9, [255, 255, 255]);
    let mut pages = ImportBatch::from_paths(vec![portrait, landscape]).pages;
    for page in &mut pages {
        page.set_paper_format(PaperFormat::A4);
    }
    let destination = folder.path().join("Document.pdf");
    std::fs::File::create(&destination)
        .unwrap()
        .write_all(b"old file")
        .unwrap();

    ExportFormat::Pdf.write(&pages, &destination).unwrap();
    let pdf = std::fs::read(destination).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.contains("/Count 2"));
    assert_eq!(pdf_sheet_sizes(&pdf), [[595.28, 841.89], [841.89, 595.28]]);
}

fn pdf_sheet_sizes(pdf: &str) -> Vec<[f32; 2]> {
    pdf.lines()
        .filter_map(|line| line.trim().strip_prefix("/MediaBox [0 0 "))
        .map(|axes| {
            let mut axes = axes.trim_end_matches(']').split_whitespace().map(|axis| {
                let points: f32 = axis.parse().unwrap();
                (points * 100.0).round() / 100.0
            });
            [axes.next().unwrap(), axes.next().unwrap()]
        })
        .collect()
}

#[test]
fn pdf_keeps_mixed_sheet_sizes_and_original_resolution() {
    let folder = tempfile::tempdir().unwrap();
    let paths = ["Original.png", "Letter.png", "Custom.png"]
        .map(|name| image_at(folder.path(), name, 150, 300, [0; 3]));
    let mut pages = ImportBatch::from_paths(paths.into()).pages;
    pages[0].set_dpi(Some([150.0; 2]));
    pages[1].set_paper_format(PaperFormat::Letter);
    pages[2].set_paper_format(PaperFormat::Custom {
        width_mm: 254.0,
        height_mm: 127.0,
    });
    let destination = folder.path().join("Mixed.pdf");
    ExportFormat::Pdf.write(&pages, &destination).unwrap();
    let bytes = std::fs::read(destination).unwrap();
    let sheet_sizes = pdf_sheet_sizes(&String::from_utf8_lossy(&bytes));
    assert_eq!(sheet_sizes, [[72.0, 144.0], [612.0, 792.0], [720.0, 360.0]]);
}

#[test]
fn invalid_export_leaves_existing_file_unmodified() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("Existing.png");
    std::fs::write(&output, b"existing content").unwrap();

    let result = ExportFormat::Png.write(&[], &output);

    assert!(matches!(result, Err(DocumentError::EmptyExport)));
    assert_eq!(std::fs::read(output).unwrap(), b"existing content");
}

#[test]
fn crop_is_reeditable_after_rotation_and_matches_full_resolution_output() {
    let image = RgbaImage::from_fn(8, 4, |x, y| Rgba([x as u8, y as u8, 200, 255]));
    let mut page = Page::from_image(image.clone().into(), "Crop.png".into()).unwrap();
    assert!(page.set_crop([0.25, 0.25, 0.75, 1.0]));
    let region = image::imageops::crop_imm(&image, 2, 1, 4, 3).to_image();
    assert_eq!(page.preview(), region);

    page.rotate(true);
    let rotated = image::imageops::rotate90(&region);
    assert_eq!(page.uncropped_dimensions(), [4, 8]);
    assert_eq!(page.dimensions(), [3, 4]);
    assert_eq!(page.crop(), [0.0, 0.25, 0.75, 0.75]);
    assert_eq!(page.preview(), rotated);
    assert_eq!(page.thumbnail(), rotated);
    assert_eq!(page.render().unwrap().into_rgba8(), rotated);

    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("Cropped.png");
    ExportFormat::Png
        .write(std::slice::from_ref(&page), &output)
        .unwrap();
    assert_eq!(image::open(output).unwrap().into_rgba8(), rotated);
    assert_eq!(page.uncropped_preview(), image::imageops::rotate90(&image));

    assert!(page.set_crop([0.25, 0.0, 1.0, 0.5]));
    page.rotate(false);
    assert_eq!(page.crop(), [0.0, 0.0, 0.5, 0.75]);
    assert!(page.set_crop([0.0, 0.0, 1.0, 1.0]));
    assert_eq!(page.render().unwrap().into_rgba8(), image);
}

#[test]
fn detail_and_tiny_crops_use_source_pixels_beyond_the_overview_resolution() {
    let mut original = RgbaImage::from_pixel(2048, 16, Rgba([255, 255, 255, 255]));
    let rightmost = Rgba([191, 8, 53, 200]);
    original.put_pixel(2047, 0, rightmost);
    let mut page = Page::from_image(original.into(), "Bed.png".into()).unwrap();
    let area = [2047.0 / 2048.0, 0.0, 1.0, 1.0 / 16.0];
    assert!(page.uncropped_preview().width() < page.uncropped_dimensions()[0]);
    let detail = page.detail_preview(area, 1024).unwrap();
    assert_eq!(detail.dimensions(), (1, 1));
    assert_eq!(*detail.get_pixel(0, 0), rightmost);
    let full = [0.0, 0.0, 1.0, 1.0];
    assert_eq!(page.detail_preview(full, 256).unwrap().width(), 256);
    assert!(matches!(
        page.detail_preview(full, 0),
        Err(DocumentError::InvalidPreviewRegion)
    ));
    assert!(page.set_crop(area));
    assert!(!page.set_crop(area));
    assert!(!page.set_crop([f32::NAN, 0.0, 1.0, 1.0]));
    assert!(!page.set_crop([1.0, 0.0, 0.0, 1.0]));
    assert_eq!(page.dimensions(), [1, 1]);
    assert_eq!(page.preview().dimensions(), (1, 1));
    assert_eq!(page.thumbnail().dimensions(), (1, 1));
    assert_eq!(page.render().unwrap().get_pixel(0, 0), rightmost);
    page.rotate(true);
    assert_eq!(page.detail_preview(page.crop(), 1024).unwrap(), detail);
}

#[test]
fn selected_page_edits_follow_reorder_and_leave_queued_output_snapshots_untouched() {
    let image = RgbaImage::new(8, 8);
    let first = Page::from_image(image.clone().into(), "First.png".into()).unwrap();
    let second = Page::from_image(image.into(), "Second.png".into()).unwrap();
    let mut document = Document::default();
    document.append(vec![first, second]);
    let queued = document.pages().to_vec();
    let selected = document.page_mut().unwrap();
    selected.set_crop([0.0, 0.25, 0.5, 1.0]);
    selected.set_paper_format(PaperFormat::Custom {
        width_mm: 120.0,
        height_mm: 80.0,
    });
    selected.set_dpi(Some([200.0; 2]));

    document.rotate(true);
    document.move_page(1);
    assert_eq!(document.page().unwrap().dimensions(), [6, 4]);
    assert_eq!(
        document.page().unwrap().paper_format().millimeters(),
        Some([80.0, 120.0])
    );
    assert_eq!(document.page().unwrap().dpi(), Some([200.0; 2]));
    assert_eq!(document.pages()[0].dimensions(), [8, 8]);
    assert_eq!(queued[0].render().unwrap().dimensions(), (8, 8));
    document
        .page_mut()
        .unwrap()
        .set_dpi(Some([f32::INFINITY; 2]));
    assert_eq!(document.page().unwrap().dpi(), None);
}
