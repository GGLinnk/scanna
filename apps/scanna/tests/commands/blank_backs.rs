//! Front-first blank handling uses physical faces before page edits.

use super::{Command, fs, run, success};
use scanna::{ImportBatch, Page, SheetSide};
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
    // The white crop from the printed source must survive another pass.
    assert!(pages.iter().all(|page| {
        page.render()
            .unwrap()
            .to_luma8()
            .pixels()
            .all(|pixel| pixel[0] == 255)
    }));
    assert!(
        pages
            .iter()
            .map(Page::source_is_blank)
            .eq([false, true, true, true])
    );
    assert_eq!(pages[0].sheet_side(), Some(SheetSide::Back));
    success(
        root,
        &[
            "convert",
            "out.tiff",
            "--skip-blank-backs",
            "-o",
            "again.tiff",
        ],
        b"",
    );
    assert_eq!(output(root, "again.tiff").len(), 4);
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
fn a_second_pass_preserves_every_front_and_targets_only_the_remaining_backs() {
    use SheetSide::{Back, Front};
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
            "-o",
            "once.tiff",
        ],
        b"",
    );
    let original = output(root, "once.tiff");
    assert!(
        original
            .iter()
            .filter_map(Page::sheet_side)
            .eq([Front, Front, Back, Front, Front, Back])
    );
    success(
        root,
        &[
            "convert",
            "once.tiff",
            "--skip-blank-backs",
            "--rotate-backs",
            "-o",
            "twice.tiff",
        ],
        b"",
    );
    let twice = output(root, "twice.tiff");
    assert_eq!(twice.len(), 6);
    for (index, page) in twice.iter().enumerate() {
        let pixels = original[index].render().unwrap();
        let expected = if matches!(index, 2 | 5) {
            pixels.rotate180()
        } else {
            pixels
        };
        assert_eq!(page.sheet_side(), original[index].sheet_side());
        assert!(page.render().unwrap() == expected);
    }
    success(
        root,
        &[
            "convert",
            "once.tiff",
            "--select-pages",
            "2-5",
            "--select-side",
            "back",
            "-o",
            "back.tiff",
        ],
        b"",
    );
    let single = output(root, "back.tiff");
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].sheet_side(), Some(Back));
    assert!(single[0].render().unwrap() == original[2].render().unwrap());
    let result = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .current_dir(root)
        .env("SCANNA_SELECT_SIDE", "front")
        .args(["convert", "once.tiff", "-o", "fronts.tiff"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let fronts = output(root, "fronts.tiff");
    assert_eq!(fronts.len(), 4);
    assert!(
        fronts
            .iter()
            .map(Page::source_is_blank)
            .eq([false, true, true, false])
    );
    let result = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .current_dir(root)
        .env("SCANNA_READ_SELECT_SIDE", "back")
        .args(["read", "once.tiff", "--json"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = String::from_utf8(result.stdout).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("42871"));
    let before = fs::read(root.join("back.tiff")).unwrap();
    for option in ["back", "other"] {
        let result = run(
            root,
            &[
                "convert",
                "fronts.tiff",
                "--select-side",
                option,
                "-o",
                "back.tiff",
            ],
            b"",
        );
        assert!(!result.status.success());
        assert_eq!(fs::read(root.join("back.tiff")).unwrap(), before);
    }
}

#[test]
fn an_unmarked_stack_is_paired_inside_the_requested_range_before_moving_views() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for value in 1..=5 {
        image::GrayImage::from_pixel(8, 8, image::Luma([value]))
            .save(root.join(format!("{value}.png")))
            .unwrap();
    }
    success(
        root,
        &[
            "convert",
            "1.png",
            "2.png",
            "3.png",
            "4.png",
            "5.png",
            "--select-pages",
            "2-5",
            "--select-side",
            "back",
            "--move-pages",
            "2",
            "--move-to",
            "before:1",
            "-o",
            "selected.tiff",
        ],
        b"",
    );
    let selected = output(root, "selected.tiff");
    assert!(
        selected
            .iter()
            .map(|p| p.render().unwrap().to_luma8().get_pixel(0, 0)[0])
            .eq([5, 3])
    );
    assert!(
        selected
            .iter()
            .all(|page| page.sheet_side() == Some(SheetSide::Back))
    );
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
