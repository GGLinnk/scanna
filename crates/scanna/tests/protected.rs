use scanna::{ExportFormat, Page};

#[test]
fn password_applies_to_the_document_and_survives_reopening() {
    let pages = [Page::from_image(image::DynamicImage::new_rgb8(48, 24), "Test".into()).unwrap()];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scan.pdf");
    ExportFormat::Pdf
        .write_protected(&pages, &path, "scanna-synthetic-test")
        .unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let mut parsed = lopdf::Document::load_mem(&bytes).unwrap();
    assert!(parsed.is_encrypted());
    assert!(parsed.decrypt("incorrect").is_err());
    let parsed = lopdf::Document::load_mem_with_options(
        &bytes,
        lopdf::LoadOptions::with_password("scanna-synthetic-test"),
    )
    .unwrap();
    assert!(!parsed.is_encrypted());
    assert_eq!(parsed.get_pages().len(), 1);
    for input in ["", "  ", "control\n", &"x".repeat(128)] {
        assert!(
            ExportFormat::Pdf
                .write_protected(&pages, &path, input)
                .is_err()
        );
    }
    assert!(
        ExportFormat::Png
            .write_protected(&pages, &path, "sample")
            .is_err()
    );
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}
