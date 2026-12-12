//! Keep page-specific turns consistent between the console, text review and export.

use super::{fs, run, success};
use scanna::ImportBatch;

#[test]
fn input_turns_precede_crops_group_selection_and_movement() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sheets: Vec<_> = (1..=4)
        .map(|index| {
            let image =
                image::GrayImage::from_fn(18, 12, |x, y| image::Luma([(index + x + y * 18) as u8]));
            image.save(root.join(format!("{index}.png"))).unwrap();
            image
        })
        .collect();
    success(
        root,
        &[
            "convert",
            "1.png",
            "2.png",
            "3.png",
            "4.png",
            "--input-group",
            "Cover",
            "--input-group",
            "File",
            "--input-group",
            "File",
            "--input-group",
            "File",
            "--select-group",
            "File",
            "--page-rotate",
            "2,4=90",
            "--page-rotate",
            "3=180",
            "--page-region",
            "2=0,0,1,0.5",
            "--page-region",
            "2=0,0.5,1,1",
            "--move-pages",
            "3",
            "--move-to",
            "before:1",
            "-o",
            "ordered.tiff",
        ],
        b"",
    );
    let result = ImportBatch::from_paths(vec![root.join("ordered.tiff")]);
    assert!(result.failures.is_empty());
    assert_eq!(result.pages.len(), 4);
    let turned = image::imageops::rotate90(&sheets[1]);
    let expected = [
        image::imageops::rotate90(&sheets[3]),
        image::imageops::crop_imm(&turned, 0, 0, 12, 9).to_image(),
        image::imageops::crop_imm(&turned, 0, 9, 12, 9).to_image(),
        image::imageops::rotate180(&sheets[2]),
    ];
    for (page, pixels) in result.pages.iter().zip(expected) {
        assert_eq!(page.render().unwrap().to_luma8(), pixels);
    }
}

#[test]
fn review_and_searchable_output_agree_on_the_corrected_crop() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("note.png"),
        include_bytes!("../../../../crates/scanna/assets/sample.png"),
    )
    .unwrap();
    let options = [
        "note.png",
        "note.png",
        "--page-rotate",
        "2=270",
        "--select-pages",
        "2",
        "--page-region",
        "2=0,0.5,1,1",
    ];
    let result = run(
        root,
        &[&["read"][..], &options, &["--review"]].concat(),
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut record: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let text = record["text"].as_str().unwrap();
    assert!(text.contains("42871"), "{text}");
    record["text"] = text.replace("42871", "90210").into();
    fs::write(root.join("edit.jsonl"), record.to_string()).unwrap();
    success(
        root,
        &[
            &["convert"][..],
            &options,
            &[
                "--auto-orient",
                "--ocr-edits",
                "edit.jsonl",
                "--ocr",
                "-o",
                "note.pdf",
            ],
        ]
        .concat(),
        b"",
    );
    let pdf = lopdf::Document::load(root.join("note.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
    let text = pdf.extract_text(&[1]).unwrap();
    assert!(text.contains("90210") && !text.contains("42871"), "{text}");
}

#[test]
fn invalid_turns_never_replace_a_previous_document_or_emit_partial_text() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    image::GrayImage::new(8, 6)
        .save(root.join("page.png"))
        .unwrap();
    fs::write(root.join("keep.tiff"), b"original").unwrap();
    for invalid in ["2-3=90", "1=270", "2=45"] {
        let options = [
            "page.png",
            "page.png",
            "--page-rotate",
            "1=180",
            "--page-rotate",
            invalid,
        ];
        let result = run(
            root,
            &[&["convert"][..], &options, &["-o", "keep.tiff"]].concat(),
            b"",
        );
        assert!(!result.status.success());
        assert_eq!(fs::read(root.join("keep.tiff")).unwrap(), b"original");
        let text = run(root, &[&["read"][..], &options].concat(), b"");
        assert!(!text.status.success() && text.stdout.is_empty());
    }
}
