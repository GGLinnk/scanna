//! Front-first blank handling uses physical faces before page edits.

use super::{Command, fs, run, success};
use scanna::ImportBatch;
use std::path::Path;

fn output(root: &Path, file: &str) -> Vec<scanna::Page> {
    let batch = ImportBatch::from_paths(vec![root.join(file)]);
    assert!(batch.failures.is_empty());
    batch.pages
}

#[test]
fn the_host_and_each_feeder_batch_keep_blank_fronts_before_framing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = ["--device", "sample", "--source", "duplex-mixed"];
    let result = run(
        root,
        &[
            &["scan"][..],
            &source,
            &[
                "--skip-blank-backs",
                "--rotate-backs",
                "--progress",
                "--book-spread",
                "--batches",
                "2",
                "--folder",
                "grouped",
                "--name",
                "{group}",
                "--split-by-group",
                "--group",
                "A",
                "--format",
                "tiff",
                "--interval",
                "60",
            ],
        ]
        .concat(),
        b"p\ngroup B\n\n",
    );
    let progress = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{progress}");
    assert_eq!(progress.matches("Received side ").count(), 16);
    success(
        root,
        &[
            &["plugin", "--no-probe"][..],
            &source,
            &["--skip-blank-backs", "--rotate-backs", "-o", "host.tiff"],
        ]
        .concat(),
        b"",
    );
    let host = output(root, "host.tiff");
    assert_eq!(host.len(), 6);
    assert!(
        host.iter()
            .map(scanna::Page::source_is_blank)
            .eq([false, true, false, true, false, false])
    );
    for group in ["grouped/A.tiff", "grouped/B.tiff"] {
        let pages = output(root, group);
        assert_eq!(pages.len(), 12);
        for (pair, original) in pages.as_chunks::<2>().0.iter().zip(&host) {
            let full = original.render().unwrap();
            for (index, half) in pair.iter().enumerate() {
                assert!(half.render().unwrap() == full.crop_imm(index as u32 * 660, 0, 660, 820));
            }
        }
    }
}

#[test]
fn the_host_can_override_blank_cleanup_without_changing_the_profile() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let config = br#"{"profiles":{"Stack":{"cleanup":{"skip_blank":true}}}}"#;
    fs::write(root.join("settings.json"), config).unwrap();
    let args = [
        "--config",
        "settings.json",
        "plugin",
        "--no-probe",
        "--device",
        "sample",
        "--source",
        "duplex-mixed",
        "--profile",
        "Stack",
        "--skip-blank-backs",
        "-o",
        "kept.tiff",
    ];
    let conflict = run(root, &args, b"");
    assert!(!conflict.status.success());
    assert!(!root.join("kept.tiff").exists());
    success(root, &[&args[..], &["--skip-blank=false"]].concat(), b"");
    assert_eq!(output(root, "kept.tiff").len(), 6);
    assert_eq!(fs::read(root.join("settings.json")).unwrap(), config);
}

#[test]
fn conversion_preserves_the_original_pairing_across_marks_moves_and_empty_crops() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let blank = image::GrayImage::from_pixel(28, 12, image::Luma([255]));
    blank.save(root.join("paper.png")).unwrap();
    let mut ink = blank;
    ink.put_pixel(0, 0, image::Luma([0]));
    ink.save(root.join("ink.png")).unwrap();
    // Page 2 is a blank front. Page 3 is a blank back. The right crop of page 5 is white.
    success(
        root,
        &[
            "convert",
            "ink.png",
            "paper.png",
            "paper.png",
            "paper.png",
            "ink.png",
            "paper.png",
            "--skip-selected-blank-backs",
            "2-5",
            "--select-pages",
            "2-6",
            "--move-pages",
            "4",
            "--move-to",
            "before:1",
            "--page-region",
            "5=0.5,0,1,1",
            "-o",
            "out.tiff",
        ],
        b"",
    );
    let pages = output(root, "out.tiff");
    assert!(pages.iter().map(scanna::Page::dimensions).eq([
        [14, 12],
        [28, 12],
        [28, 12],
        [28, 12]
    ]));
    assert!(pages.iter().all(scanna::Page::source_is_blank));
}

#[test]
fn reading_uses_the_same_physical_positions_as_conversion() {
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
            "--pages",
            "4",
            "-o",
            "stack.tiff",
        ],
        b"",
    );
    for (name, value) in [
        ("SCANNA_READ_SKIP_BLANK_BACKS", "true"),
        ("SCANNA_READ_SKIP_SELECTED_BLANK_BACKS", "1-4"),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_scanna"))
            .current_dir(root)
            .env(name, value)
            .args(["read", "stack.tiff", "--select-pages", "2-4", "--json"])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let words = String::from_utf8(result.stdout).unwrap();
        let pages: Vec<_> = words.lines().collect();
        assert_eq!(pages.len(), 2);
        assert!(!pages[0].contains("42871"));
        assert!(pages[1].contains("42871"));
    }
}

#[test]
fn incompatible_cleanup_or_empty_output_never_changes_a_destination() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("kept.tiff"), b"existing").unwrap();
    image::GrayImage::from_pixel(24, 8, image::Luma([255]))
        .save(root.join("white.png"))
        .unwrap();
    for options in [
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "platen",
            "--progress",
        ][..],
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "adf",
            "--progress",
        ],
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--progress",
            "--skip-blank",
        ],
        &["convert", "white.png", "white.png", "--select-pages", "2"],
        &[
            "convert",
            "white.png",
            "white.png",
            "--skip-selected-blank-backs",
            "1-2",
        ],
    ] {
        let result = run(
            root,
            &[options, &["--skip-blank-backs", "-o", "kept.tiff"]].concat(),
            b"",
        );
        assert!(!result.status.success(), "{options:?}");
        assert!(!String::from_utf8_lossy(&result.stderr).contains("Received side"));
        assert_eq!(fs::read(root.join("kept.tiff")).unwrap(), b"existing");
    }
}
