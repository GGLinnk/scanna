use super::{fs, run, success};
use scanna::{ImportBatch, Page};
use std::path::Path;

fn original(root: &Path) {
    for number in 1..=3 {
        image::GrayImage::from_pixel(20 + number, 16, image::Luma([number as u8]))
            .save(root.join(format!("{number}.png")))
            .unwrap();
    }
    success(
        root,
        &["convert", "1.png", "2.png", "3.png", "-o", "book.tiff"],
        b"",
    );
}

fn sizes(path: &Path) -> Vec<[u32; 2]> {
    let batch = ImportBatch::from_paths(vec![path.to_owned()]);
    assert!(batch.failures.is_empty());
    batch.pages.iter().map(Page::dimensions).collect()
}

#[test]
fn the_selected_area_replaces_one_page_without_adjusting_neighbors() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    original(root);
    let source = fs::read(root.join("book.tiff")).unwrap();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--document",
            "book.tiff",
            "--rescan-page",
            "2",
            "--region",
            "0,0,0.25,1",
            "--region",
            "0.25,0,1,1",
            "--rescan-region",
            "2",
            "--rotate",
            "90",
            "-o",
            "updated.tiff",
        ],
        b"",
    );
    assert_eq!(
        sizes(&root.join("updated.tiff")),
        [[21, 16], [820, 990], [23, 16]]
    );
    assert_eq!(fs::read(root.join("book.tiff")).unwrap(), source);
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "adf",
            "--document",
            "book.tiff",
            "--rescan-page",
            "3",
            "-o",
            "simplex.tiff",
        ],
        b"",
    );
    assert_eq!(
        sizes(&root.join("simplex.tiff")),
        [[21, 16], [22, 16], [1320, 820]]
    );
}

#[test]
fn inserted_faces_and_series_keep_their_order_across_document_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    original(root);
    for (name, mode, input) in [
        ("spread.tiff", &["--series", "2"][..], &b"\n"[..]),
        (
            "duplex.tiff",
            &["--source", "duplex", "--pages", "2"],
            &b""[..],
        ),
    ] {
        let mut args = vec![
            "scan",
            "--device",
            "sample",
            "--document",
            "book.tiff",
            "--document",
            "1.png",
            "--insert-after",
            "2",
            "--region",
            "0,0,0.25,1",
            "--region",
            "0.25,0,1,1",
            "-o",
            name,
        ];
        args.extend_from_slice(mode);
        success(root, &args, input);
        assert_eq!(
            sizes(&root.join(name)),
            [
                [21, 16],
                [22, 16],
                [330, 820],
                [990, 820],
                [330, 820],
                [990, 820],
                [23, 16],
                [21, 16]
            ]
        );
    }
}

#[test]
fn invalid_placements_and_blank_replacements_preserve_every_input() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    original(root);
    let path = root.join("book.tiff");
    let bytes = fs::read(&path).unwrap();
    for options in [
        &["--rescan-page", "0"][..],
        &["--insert-after", "1", "--rescan-page", "2"],
        &["--insert-after", "4"],
        &["--rescan-page", "5"],
        &["--rescan-page", "2", "--source", "duplex"],
        &["--rescan-page", "2", "--series", "3"],
        &[
            "--rescan-page",
            "1",
            "--region",
            "0,0,0.5,1",
            "--region",
            "0.5,0,1,1",
        ],
        &[
            "--rescan-page",
            "1",
            "--rescan-region",
            "2",
            "--region",
            "0,0,0.5,1",
        ],
        &["--insert-after", "2", "--rescan-region", "1"],
        &[],
    ] {
        let mut args = vec![
            "scan",
            "--device",
            "sample",
            "--document",
            "book.tiff",
            "-o",
            "failed.tiff",
        ];
        args.extend_from_slice(options);
        assert!(!run(root, &args, b"").status.success(), "{args:?}");
        assert!(!root.join("failed.tiff").exists());
    }
    let result = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--document",
            "book.tiff",
            "--rescan-page",
            "1",
            "-o",
            "book.tiff",
        ],
        b"",
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("already exists"));
    let blank = root.join("blank.png");
    image::GrayImage::from_pixel(100, 40, image::Luma([255]))
        .save(&blank)
        .unwrap();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            &format!("file:{}", blank.display()),
            "--document",
            "book.tiff",
            "--rescan-page",
            "2",
            "--skip-blank",
            "-o",
            "blank.tiff",
        ],
        b"",
    );
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("No pages remain"),
        "{:?}",
        result.stderr
    );
    assert!(!root.join("blank.tiff").exists());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn an_ambiguous_rescan_recovers_all_candidates_beside_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    original(root);
    let path = root.join("book.tiff");
    let source = fs::read(&path).unwrap();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            &format!("file:{}", path.display()),
            "--document",
            "book.tiff",
            "--rescan-page",
            "1",
            "--password-stdin",
            "-o",
            "edit.pdf",
        ],
        b"synthetic\n",
    );
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("A rescan needs one page"),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!root.join("edit.pdf").exists());
    let bytes = fs::read(root.join("edit.recovered-1.pdf")).unwrap();
    let pdf = lopdf::Document::load_mem_with_options(
        &bytes,
        lopdf::LoadOptions::with_password("synthetic"),
    )
    .unwrap();
    assert_eq!(pdf.get_pages().len(), 3);
    assert_eq!(fs::read(&path).unwrap(), source);
}

#[test]
fn stopping_early_inserts_only_finished_pages_and_each_feeder_batch_starts_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    original(root);
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "5",
            "--document",
            "book.tiff",
            "--insert-after",
            "1",
            "-o",
            "stopped.tiff",
        ],
        b"\nq\n",
    );
    assert_eq!(
        sizes(&root.join("stopped.tiff")),
        [[21, 16], [1320, 820], [1320, 820], [22, 16], [23, 16]]
    );
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "adf",
            "--batches",
            "2",
            "--document",
            "book.tiff",
            "--insert-after",
            "3",
            "--folder",
            "out",
            "--name",
            "Batch {counter:02}",
            "--format",
            "tiff",
        ],
        b"\n",
    );
    for name in ["Batch 01.tiff", "Batch 02.tiff"] {
        assert_eq!(
            sizes(&root.join("out").join(name)),
            [[21, 16], [22, 16], [23, 16], [1320, 820], [1320, 820]]
        );
    }
}
