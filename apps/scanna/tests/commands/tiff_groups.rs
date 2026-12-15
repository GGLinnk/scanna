//! Check opt-in TIFF groups through series, conversion, reading and print preview.

use super::{fs, run, success, support};
use scanna::{ImportBatch, Page, SheetSide};
use std::path::Path;

fn names(root: &Path, file: &str) -> serde_json::Value {
    let output = run(root, &["groups", file], b"");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn a_flatbed_series_can_keep_several_groups_in_one_tiff() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "4",
            "--group",
            "A",
            "--keep-tiff-groups",
            "-o",
            "series.tiff",
        ],
        "group Café, June\n\nungroup\n\ngroup A\n\n".as_bytes(),
    );
    assert_eq!(
        names(root, "series.tiff"),
        serde_json::json!(["A", "Café, June", null, "A"])
    );
    let before = fs::read(root.join("series.tiff")).unwrap();
    success(
        root,
        &[
            "convert",
            "series.tiff",
            "--select-group",
            "A",
            "--print-preview",
            "-o",
            "group.pdf",
        ],
        b"",
    );
    let pdf = lopdf::Document::load(root.join("group.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
    let read = run(
        root,
        &[
            "read",
            "series.tiff",
            "--select-group",
            "Café, June",
            "--json",
        ],
        b"",
    );
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    let layer = String::from_utf8(read.stdout).unwrap();
    assert_eq!(layer.lines().count(), 1);
    assert!(layer.contains("42871"));
    success(
        root,
        &[
            "convert",
            "series.tiff",
            "--select-pages",
            "1-3",
            "--select-group",
            "A",
            "-o",
            "public.tif",
        ],
        b"",
    );
    assert_eq!(names(root, "public.tif"), serde_json::json!([null]));
    success(
        root,
        &[
            "convert",
            "series.tiff",
            "--groups",
            "X,Y,X,Y",
            "--keep-tiff-groups",
            "-o",
            "renamed.tif",
        ],
        b"",
    );
    assert_eq!(
        names(root, "renamed.tif"),
        serde_json::json!(["X", "Y", "X", "Y"])
    );
    let missing = run(
        root,
        &[
            "convert",
            "series.tiff",
            "--select-group",
            "Unknown",
            "-o",
            "series.tiff",
        ],
        b"",
    );
    assert!(!missing.status.success());
    assert_eq!(fs::read(root.join("series.tiff")).unwrap(), before);
}

#[test]
fn stored_groups_follow_their_original_sides_and_explicit_names_override_them() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex-mixed",
            "--skip-blank-backs",
            "--group",
            "Sheet",
            "--keep-tiff-groups",
            "-o",
            "source.tif",
        ],
        b"",
    );
    success(
        root,
        &[
            "convert",
            "source.tif",
            "--select-group",
            "Sheet",
            "--select-side",
            "back",
            "--book-spread",
            "--keep-tiff-groups",
            "-o",
            "backs.tiff",
        ],
        b"",
    );
    let batch = ImportBatch::from_paths(vec![root.join("backs.tiff")]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages.len(), 4);
    for page in batch.pages {
        assert_eq!(page.group(), Some("Sheet"));
        assert_eq!(page.sheet_side(), Some(SheetSide::Back));
        assert_eq!(page.dimensions(), [660, 820]);
    }
    success(
        root,
        &[
            "convert",
            "backs.tiff",
            "--input-group",
            "One",
            "--input-group",
            "Two",
            "--input-group",
            "One",
            "--input-group",
            "Two",
            "--keep-tiff-groups",
            "--folder",
            "split",
            "--name",
            "{group}",
            "--format",
            "pdf",
            "--also",
            "tiff",
        ],
        b"",
    );
    for name in ["One", "Two"] {
        let path = format!("split/{name}.tiff");
        assert_eq!(names(root, &path), serde_json::json!([name, name]));
    }
    let missing = run(
        root,
        &["read", "backs.tiff", "--select-group", "sheet"],
        b"",
    );
    assert!(!missing.status.success() && missing.stdout.is_empty());
    let refused = run(
        root,
        &[
            "convert",
            "source.tif",
            "--keep-tiff-groups",
            "-o",
            "bad.pdf",
        ],
        b"",
    );
    assert!(!refused.status.success() && !root.join("bad.pdf").exists());
}

#[test]
fn existing_groups_can_be_copied_before_filtering_and_expanding_areas() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "4",
            "--group",
            "A",
            "--keep-tiff-groups",
            "-o",
            "series.tiff",
        ],
        "group Juin, Lyon\n\nungroup\n\ngroup B\n\n".as_bytes(),
    );
    let before = fs::read(root.join("series.tiff")).unwrap();
    success(
        root,
        &[
            "convert",
            "series.tiff",
            "--group-like",
            "1,3=2",
            "--page-group",
            "2=Été=2026",
            "--page-group",
            "4=",
            "--book-spread",
            "--keep-tiff-groups",
            "-o",
            "book.tiff",
        ],
        b"",
    );
    assert_eq!(
        names(root, "book.tiff"),
        serde_json::json!([
            "Juin, Lyon",
            "Juin, Lyon",
            "Été=2026",
            "Été=2026",
            "Juin, Lyon",
            "Juin, Lyon",
            null,
            null
        ])
    );
    success(
        root,
        &[
            "convert",
            "series.tiff",
            "--group-like",
            "4=1",
            "--group-like",
            "1=4",
            "--select-group",
            "B",
            "-o",
            "private.tiff",
        ],
        b"",
    );
    assert_eq!(names(root, "private.tiff"), serde_json::json!([null]));
    for command in ["read", "histogram"] {
        let mut args = vec![
            command,
            "series.tiff",
            "--page-group",
            "2=New",
            "--group-like",
            "1,3=2",
            "--select-group",
            "Juin, Lyon",
        ];
        if command == "read" {
            args.push("--json");
        }
        let result = run(root, &args, b"");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let output = String::from_utf8(result.stdout).unwrap();
        assert_eq!(output.lines().count(), 2);
        if command == "histogram" {
            for line in output.lines() {
                let entry: serde_json::Value = serde_json::from_str(line).unwrap();
                assert_eq!(entry["group"], "Juin, Lyon");
            }
        }
    }
    for (extra, diagnostic) in [
        (vec!["--group-like", "1=3"], "has no group"),
        (vec!["--group-like", "2=5"], "outside the document"),
        (
            vec!["--page-group", "1-3=New", "--group-like", "3=1"],
            "more than one group",
        ),
        (
            vec!["--page-group", "2=New", "--page-group", "5="],
            "from 1 to 4",
        ),
        (
            vec!["--page-group", "2=New", "--source-groups", "clear"],
            "--source-groups clear",
        ),
        (vec!["--group-like", "3=1", "--group", "Other"], "--group"),
        (
            vec!["--page-group", "3=New", "--groups", "One,Two,Three,Four"],
            "--groups",
        ),
    ] {
        let mut args = vec![
            "convert",
            "series.tiff",
            "--keep-tiff-groups",
            "-o",
            "series.tiff",
        ];
        args.extend(extra);
        let result = run(root, &args, b"");
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && message.contains(diagnostic),
            "{message}"
        );
        assert_eq!(fs::read(root.join("series.tiff")).unwrap(), before);
    }
}

#[test]
fn a_mismatched_list_recovers_the_scan_without_publishing_partial_names() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("old.tiff"), b"original").unwrap();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--groups",
            "Too,Many",
            "--keep-tiff-groups",
            "-o",
            "old.tiff",
        ],
        b"",
    );
    assert!(!result.status.success());
    assert_eq!(fs::read(root.join("old.tiff")).unwrap(), b"original");
    assert_eq!(
        names(root, "old.recovered-1.tiff"),
        serde_json::json!([null])
    );
    let disabled = support::client()
        .current_dir(root)
        .env("SCANNA_KEEP_TIFF_GROUPS", "true")
        .args([
            "convert",
            "old.recovered-1.tiff",
            "--group",
            "Private",
            "--keep-tiff-groups=false",
            "-o",
            "plain.tiff",
        ])
        .output()
        .unwrap();
    assert!(disabled.status.success());
    assert_eq!(names(root, "plain.tiff"), serde_json::json!([null]));
}

#[test]
fn a_label_cannot_change_the_destination_folder_or_leak_into_a_plain_copy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut page =
        Page::from_image(image::DynamicImage::new_luma8(8, 8), "invoice".into()).unwrap();
    page.set_group("../unrelated");
    page.include_group_in_tiff(true);
    scanna::ExportFormat::Tiff
        .write_new(&[page], &root.join("source.tif"))
        .unwrap();
    success(
        root,
        &[
            "convert",
            "source.tif",
            "--folder",
            "files",
            "--split-by-group",
            "--name",
            "{group}",
            "--format",
            "tiff",
        ],
        b"",
    );
    let paths = fs::read_dir(root.join("files"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(paths.len(), 1);
    assert!(paths[0].path().is_file());
    assert!(!root.join("unrelated.tiff").exists());
    let batch = ImportBatch::from_paths(vec![paths[0].path()]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages[0].group(), None);
}

#[test]
fn a_file_series_can_remove_and_restore_incoming_names_after_a_physical_crop() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--groups",
            "Été,April",
            "--keep-tiff-groups",
            "-o",
            "pair.tiff",
        ],
        b"",
    );
    let path = root.join("pair.tiff");
    let before = fs::read(&path).unwrap();
    let device = scanna::Scanner::from_file(&path).unwrap();
    success(
        root,
        &[
            "scan",
            "--device",
            &device.id,
            "--series",
            "4",
            "--group",
            "Book",
            "--scan-area",
            "0,0,10,10",
            "--book-spread",
            "--keep-tiff-groups",
            "-o",
            "result.tiff",
        ],
        b"ungroup\n\nsource\n\nq\n",
    );
    assert_eq!(
        names(root, "result.tiff"),
        serde_json::json!([
            "Book", "Book", "Book", "Book", null, null, null, null, "Été", "Été", "April", "April"
        ])
    );
    let batch = ImportBatch::from_paths(vec![root.join("result.tiff")]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages.len(), 12);
    for sheet in batch.pages.as_chunks::<4>().0 {
        use SheetSide::{Back, Front};
        assert!(
            sheet
                .iter()
                .filter_map(Page::sheet_side)
                .eq([Front, Front, Back, Back])
        );
        assert!(
            sheet
                .iter()
                .all(|p| p.dimensions()[1] < 820 && p.tiff_group().is_none())
        );
    }
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn source_group_overrides_apply_to_the_current_job_only() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--group",
            "Original",
            "--keep-tiff-groups",
            "-o",
            "a.tif",
        ],
        b"",
    );
    let settings = br#"{"profiles":{"April":{"group":"Saved"}}}"#;
    fs::write(root.join("profiles.json"), settings).unwrap();
    for (name, mode, expected) in [
        ("remove.tif", None, serde_json::json!([null])),
        ("retain.tif", Some("keep"), serde_json::json!(["Original"])),
    ] {
        let mut client = support::client();
        client
            .current_dir(root)
            .env("SCANNA_SOURCE_GROUPS", "clear")
            .args([
                "--config",
                "profiles.json",
                "convert",
                "a.tif",
                "--profile",
                "April",
                "--keep-tiff-groups",
                "-o",
                name,
            ]);
        if let Some(value) = mode {
            client.args(["--source-groups", value]);
        }
        let output = client.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(names(root, name), expected);
    }
    assert_eq!(fs::read(root.join("profiles.json")).unwrap(), settings);
    let refused = run(
        root,
        &[
            "convert",
            "a.tif",
            "--source-groups",
            "keep",
            "--group",
            "Other",
            "-o",
            "invalid.tif",
        ],
        b"",
    );
    assert!(!refused.status.success());
    assert!(!root.join("invalid.tif").exists());
}
