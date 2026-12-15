//! Exercise print content on a machine without a configured printer.

use super::{fs, run, success, support};

#[test]
fn print_preview_selects_and_turns_each_area_before_export() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (name, width) in [("front.png", 91), ("back.png", 55)] {
        image::GrayImage::new(width, 31)
            .save(root.join(name))
            .unwrap();
    }
    let before = fs::read(root.join("front.png")).unwrap();
    let output = support::client()
        .current_dir(root)
        .env("SCANNA_PRINT_PREVIEW", "true")
        .args([
            "convert",
            "front.png",
            "back.png",
            "--select-pages",
            "2,1,1",
            "--input-group",
            "Book",
            "--input-group",
            "Other",
            "--select-group",
            "Book",
            "--book-spread",
            "--rotate",
            "90",
            "-o",
            "check.pdf",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    let pdf = lopdf::Document::load(root.join("check.pdf")).unwrap();
    let sizes: Vec<_> = pdf
        .get_pages()
        .values()
        .map(|id| {
            let image = &pdf.get_page_images(*id).unwrap()[0];
            (image.width, image.height)
        })
        .collect();
    assert_eq!(sizes, [(31, 46), (31, 45)]);
    assert_eq!(before, fs::read(root.join("front.png")).unwrap());
}

#[test]
fn preview_refuses_conflicts_and_existing_files_before_scanning() {
    let root = tempfile::tempdir().unwrap();
    let existing = root.path().join("previous.pdf");
    fs::write(&existing, b"preserve").unwrap();
    for flags in [
        &["--print-to", "Missing"][..],
        &["--ocr"],
        &["--after-save", "missing"],
        &["--quality", "42"],
        &["--jxl-quality", "42"],
    ] {
        let args = [
            &[
                "scan",
                "--device",
                "sample",
                "--print-preview",
                "-o",
                "preview.pdf",
            ][..],
            flags,
        ]
        .concat();
        assert_eq!(run(root.path(), &args, b"").status.code(), Some(2));
    }
    for file in ["previous.pdf", "preview.png"] {
        let result = run(
            root.path(),
            &[
                "scan",
                "--device",
                "sample",
                "--progress",
                "--print-preview",
                "-o",
                file,
            ],
            b"",
        );
        assert!(!result.status.success());
        assert!(!String::from_utf8_lossy(&result.stderr).contains("Received side"));
    }
    assert_eq!(fs::read(existing).unwrap(), b"preserve");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn early_stop_preserves_both_crops_without_running_profile_automation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let absent = root.join("missing-program.exe");
    let config = serde_json::json!({"profiles": {"Book": {
        "export": {"after_save": absent, "jpeg_quality": 63},
        "format": "SearchablePdf"
    }}});
    fs::write(root.join("settings.json"), config.to_string()).unwrap();
    for (file, series) in [("early.pdf", "0"), ("complete.pdf", "1")] {
        success(
            root,
            &[
                "--config",
                "settings.json",
                "scan",
                "--device",
                "sample",
                "--color",
                "gray",
                "--profile",
                "Book",
                "--series",
                series,
                "--interval",
                "0",
                "--password-stdin",
                "--print-preview",
                "--book-spread",
                "-o",
                file,
            ],
            b"test-only\nq\n",
        );
        let bytes = fs::read(root.join(file)).unwrap();
        let mut locked = lopdf::Document::load_mem(&bytes).unwrap();
        assert!(locked.is_encrypted());
        assert!(locked.decrypt("other").is_err());
        let pdf = lopdf::Document::load_mem_with_options(
            &bytes,
            lopdf::LoadOptions::with_password("test-only"),
        )
        .unwrap();
        assert_eq!(pdf.get_pages().len(), 2);
        for id in pdf.get_pages().values() {
            let image = &pdf.get_page_images(*id).unwrap()[0];
            assert_eq!(image.width, 660);
            assert_eq!(image.filters.as_ref().unwrap(), &["FlateDecode"]);
            assert!(pdf.get_page_fonts(*id).unwrap().is_empty());
        }
    }
}
