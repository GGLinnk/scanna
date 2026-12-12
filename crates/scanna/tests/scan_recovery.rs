//! Recover only the views completed before a processing or export error.

use image::{Rgb, RgbImage};
use scanna::{Cleanup, DocumentError, ExportFormat, Page, ScanProfile};

fn page(width: u32) -> Page {
    let image = RgbImage::from_fn(width, 10, |x, y| Rgb([x as u8, y as u8, 41]));
    Page::from_image(image.into(), "Sheet".into()).unwrap()
}

#[test]
fn only_finished_crops_survive_a_late_processing_error() {
    let mut profile = ScanProfile {
        regions: vec![[0., 0., 0.75, 1.], [0.75, 0., 1., 1.]],
        cleanup: Cleanup {
            pixel_crop: Some([1, 0, 5, 6]),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut output = vec![page(42)];
    let error = profile
        .process_into(vec![page(12)], &mut output)
        .unwrap_err();
    assert!(matches!(error, DocumentError::InvalidCrop { .. }));
    assert_eq!(output.len(), 2);
    assert_eq!(output[0].dimensions(), [42, 10]);
    assert_eq!(output[1].dimensions(), [5, 6]);
    assert_eq!(
        output[1].render().unwrap().to_rgb8()[(0, 0)],
        Rgb([1, 0, 41])
    );
    profile.regions[0][2] = 2.;
    assert!(profile.process_into(vec![page(12)], &mut output).is_err());
    assert_eq!(output.len(), 2);
}

#[test]
fn a_file_recovery_reserves_numbered_siblings_in_scan_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sheet.jpg");
    let other = path.with_file_name("sheet.recovered-2.png");
    for previous in [&path, &other] {
        std::fs::write(previous, b"old image").unwrap();
    }
    let mut profile = ScanProfile {
        format: ExportFormat::Jpeg,
        ..Default::default()
    };
    profile.export.after_save = Some(dir.path().join("not-a-command"));
    let pages = [page(4), page(10), page(12)];
    let paths = profile
        .recover_after_failure(&pages, Some(&path), None)
        .unwrap();
    assert_eq!(paths.len(), 3);
    for ((file, expected), index) in paths.iter().zip(pages).zip([1, 3, 4]) {
        assert_eq!(
            *file,
            dir.path().join(format!("sheet.recovered-{index}.png"))
        );
        assert_eq!(
            image::open(file).unwrap().to_rgb8(),
            expected.render().unwrap().to_rgb8()
        );
    }
    for previous in [&path, &other] {
        assert_eq!(std::fs::read(previous).unwrap(), b"old image");
    }
}

#[test]
fn a_protected_recovery_ignores_ocr_copies_and_external_actions() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile {
        format: ExportFormat::SearchablePdf,
        ..Default::default()
    };
    profile.output.directory = dir.path().to_owned();
    profile.output.template = "blocked/{title}".into();
    profile.batch.max_pages = 2;
    profile.batch.copies.push(ExportFormat::Png);
    profile.batch.contact_sheet = Some(Default::default());
    profile.export.after_save = Some(dir.path().join("not-a-command"));
    profile.export.recognition.provider = scanna::OcrProvider::Tesseract;
    let pages = [page(5), page(6), page(7)];
    let password = "test-destination";
    let paths = profile
        .recover_after_failure(&pages, None, Some(password))
        .unwrap();
    assert_eq!(dir.path().read_dir().unwrap().count(), 2);
    assert_eq!(paths.len(), 2);
    let mut widths = Vec::new();
    for (path, count) in paths.iter().zip([2, 1]) {
        let bytes = std::fs::read(path).unwrap();
        assert!(lopdf::Document::load_mem(&bytes).unwrap().is_encrypted());
        let pdf = lopdf::Document::load_mem_with_options(
            &bytes,
            lopdf::LoadOptions::with_password(password),
        )
        .unwrap();
        assert_eq!(pdf.get_pages().len(), count);
        for id in pdf.page_iter() {
            widths.push(pdf.get_page_images(id).unwrap()[0].width);
        }
    }
    assert_eq!(widths, [5, 6, 7]);
}

#[test]
fn invalid_protection_and_unwritable_destinations_never_create_a_plain_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("file");
    std::fs::write(&blocked, b"untouched").unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = blocked.clone();
    let pages = [page(9)];
    assert!(
        profile
            .recover_after_failure(&pages, None, Some("fixture"))
            .is_err()
    );
    let path = dir.path().join("book.pdf");
    assert!(
        profile
            .recover_after_failure(&pages, Some(&path), Some(" "))
            .is_err()
    );
    profile.format = ExportFormat::Text;
    assert!(
        profile
            .recover_after_failure(&pages, Some(&path), Some("fixture"))
            .is_err()
    );
    assert!(
        profile
            .recover_after_failure(&[], Some(&path), None)
            .is_err()
    );
    assert_eq!(std::fs::read(blocked).unwrap(), b"untouched");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[test]
fn print_recovery_uses_new_files_and_preserves_every_finished_view_once() {
    use scanna::printer::recover;
    use std::fs;

    assert!(matches!(recover(&[]), Err(DocumentError::EmptyExport)));
    let pages = [page(4), page(16), page(8)];
    let first = recover(&pages).unwrap();
    let before = fs::read(&first).unwrap();
    let second = recover(&pages).unwrap();
    assert_ne!(first.parent(), second.parent());
    assert_eq!(fs::read(&first).unwrap(), before);
    for path in [first, second] {
        assert_eq!(path.file_name().unwrap(), "Recovered.pdf");
        let parent = path.parent().unwrap();
        assert_eq!(parent.parent().unwrap(), std::env::temp_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(parent).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let pdf = lopdf::Document::load(&path).unwrap();
        let widths: Vec<_> = pdf
            .get_pages()
            .into_values()
            .map(|id| pdf.get_page_images(id).unwrap()[0].width)
            .collect();
        assert_eq!(widths, [4, 16, 8]);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(parent).unwrap();
    }
}
