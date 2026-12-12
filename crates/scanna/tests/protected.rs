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

#[test]
fn normalization_cannot_reduce_a_password_to_nothing_or_truncate_it() {
    assert!(!ExportFormat::valid_password("\u{ad}"));
    assert!(!ExportFormat::valid_password("\u{00a0}\u{ad}"));
    assert!(!ExportFormat::valid_password(&"\u{2167}".repeat(32)));
    assert!(ExportFormat::valid_password(&"x".repeat(127)));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("normalized.pdf");
    let page = Page::from_image(image::DynamicImage::new_rgb8(48, 24), "Test".into()).unwrap();
    ExportFormat::Pdf
        .write_protected(&[page], &path, "page \u{2167}")
        .unwrap();
    let bytes = std::fs::read(path).unwrap();
    let reopened = lopdf::Document::load_mem_with_options(
        &bytes,
        lopdf::LoadOptions::with_password("page VIII"),
    )
    .unwrap();
    assert_eq!(reopened.get_pages().len(), 1);
}

#[test]
fn group_limits_never_publish_plain_companions_to_a_protected_folder() {
    use scanna::{ContactSheet, DocumentError, ScanProfile};
    let temp = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = temp.path().join("private");
    profile.output.template = "{group}/Part {counter:02}".into();
    profile.batch.per_group = true;
    profile.batch.max_pages = 2;
    let page = Page::from_image(image::DynamicImage::new_rgb8(48, 24), "Test".into()).unwrap();
    let mut pages = vec![page; 4];
    for (p, group) in pages.iter_mut().zip(["Blue", "Green", "Blue", "Blue"]) {
        p.set_group(group);
    }
    let export =
        |profile: &ScanProfile| profile.save_batch_protected(&pages, "Test", "synthetic-only");
    profile.batch.contact_sheet = Some(ContactSheet::default());
    assert!(matches!(
        export(&profile),
        Err(DocumentError::UnprotectedCopies)
    ));
    profile.batch.contact_sheet = None;
    profile.batch.copies.push(ExportFormat::Tiff);
    assert!(matches!(
        export(&profile),
        Err(DocumentError::UnprotectedCopies)
    ));
    profile.batch.copies.clear();
    profile.format = ExportFormat::Png;
    assert!(matches!(
        export(&profile),
        Err(DocumentError::UnprotectedCopies)
    ));
    profile.format = ExportFormat::Pdf;
    assert!(profile.save_batch_protected(&pages, "Test", "").is_err());
    assert!(!profile.output.directory.exists());
    let paths = export(&profile).unwrap();
    assert_eq!(paths.len(), 3);
    for ((path, expected), count) in paths
        .iter()
        .zip(["Blue/Part 01.pdf", "Blue/Part 02.pdf", "Green/Part 01.pdf"])
        .zip([2, 1, 1])
    {
        assert_eq!(path, &profile.output.directory.join(expected));
        let bytes = std::fs::read(path).unwrap();
        assert!(lopdf::Document::load_mem(&bytes).unwrap().is_encrypted());
        let doc = lopdf::Document::load_mem_with_options(
            &bytes,
            lopdf::LoadOptions::with_password("synthetic-only"),
        )
        .unwrap();
        assert_eq!(doc.get_pages().len(), count);
    }
    let next = export(&profile).unwrap();
    assert!(next.iter().all(|path| !paths.contains(path)));
    assert!(
        !serde_json::to_string(&profile)
            .unwrap()
            .contains("synthetic-only")
    );
}
