//! Verify the exact JPEG payload and the redaction boundary of a cropped export.

use image::{Rgb, RgbImage, codecs::jpeg::JpegEncoder};
use scanna::{ExportFormat, ImportBatch, Page};
use std::fs;

fn jpeg() -> Vec<u8> {
    let image = RgbImage::from_fn(160, 80, |x, y| Rgb([x as u8, y as u8, (x + y) as u8]));
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 82)
        .encode_image(&image)
        .unwrap();
    bytes
}

#[test]
fn unchanged_scan_preserves_the_original_bitstream_but_a_crop_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("scan.jpg");
    let pdf = dir.path().join("result.pdf");
    let copy = dir.path().join("copy.jpg");
    let bytes = jpeg();
    fs::write(&source, &bytes).unwrap();
    let batch = ImportBatch::from_paths(vec![source]);
    ExportFormat::Jpeg.write(&batch.pages, &copy).unwrap();
    assert!(fs::read(&copy).unwrap().as_slice() == bytes);
    ExportFormat::Pdf.write(&batch.pages, &pdf).unwrap();
    let embedded = fs::read(&pdf).unwrap();
    assert!(embedded.windows(bytes.len()).any(|data| data == bytes));
    let crop = batch.pages[0].regions(&[[0., 0., 0.5, 1.]]).unwrap();
    ExportFormat::Pdf.write(&crop, &pdf).unwrap();
    assert!(
        !fs::read(&pdf)
            .unwrap()
            .windows(bytes.len())
            .any(|data| data == bytes)
    );
    ExportFormat::Jpeg.write(&crop, &copy).unwrap();
    assert_eq!(image::image_dimensions(copy).unwrap(), (80, 80));
}

#[test]
fn hidden_comments_and_trailing_content_are_not_republished() {
    let source = jpeg();
    let mut commented = source.clone();
    commented.splice(2..2, [0xff, 0xfe, 0, 6, b't', b'e', b's', b't']);
    let mut appended = source;
    appended.extend_from_slice(b"private");
    for bytes in [commented, appended] {
        let page = Page::from_encoded(&bytes, "test".into()).unwrap();
        assert_eq!(page.snapshot_path().extension().unwrap(), "png");
    }
}

#[test]
fn explicit_quality_changes_both_outputs_and_rejects_bad_values_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let source = jpeg();
    let pages = [Page::from_encoded(&source, "test".into()).unwrap()];
    for format in [ExportFormat::Pdf, ExportFormat::Jpeg] {
        let path = dir.path().join(format.extension());
        let mut settings = scanna::ExportSettings {
            jpeg_quality: Some(12),
            ..Default::default()
        };
        format
            .write_with(&pages, &path, &settings, false, None)
            .unwrap();
        let data = fs::read(&path).unwrap();
        assert!(!data.windows(source.len()).any(|part| part == source));
        settings.jpeg_quality = Some(0);
        assert!(
            format
                .write_with(&pages, &path, &settings, true, None)
                .is_err()
        );
        assert_eq!(fs::read(path).unwrap(), data);
    }
}
