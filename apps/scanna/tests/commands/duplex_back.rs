//! Turn the physical backs before filtering, group selection and crop ordering.

use super::{Command, fs, run, success};
use scanna::ImportBatch;

#[test]
fn the_feeder_and_the_host_turn_the_same_sides_in_each_batch() {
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
            "-o",
            "original.tiff",
        ],
        b"",
    );
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--batches",
            "2",
            "--interval",
            "60",
            "--rotate-backs",
            "--folder",
            "sheets",
            "--split-by-group",
            "--name",
            "{group}",
            "--group",
            "East",
            "--format",
            "tiff",
        ],
        b"p\ngroup West\n\n",
    );
    success(
        root,
        &[
            "plugin",
            "--no-probe",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--rotate-backs",
            "-o",
            "host.tiff",
        ],
        b"",
    );
    let original = ImportBatch::from_paths(vec![root.join("original.tiff")]);
    assert_eq!(original.pages.len(), 4);
    for file in ["sheets/East.tiff", "sheets/West.tiff", "host.tiff"] {
        let corrected = ImportBatch::from_paths(vec![root.join(file)]);
        assert!(corrected.failures.is_empty(), "{file}");
        assert_eq!(corrected.pages.len(), 4);
        for (i, page) in corrected.pages.iter().enumerate() {
            let raw = original.pages[i].render().unwrap();
            let expected = if i % 2 == 0 { raw } else { raw.rotate180() };
            assert!(page.render().unwrap() == expected, "{file}, side {}", i + 1);
        }
    }
}

#[test]
fn filtering_and_moving_keep_the_original_back_before_a_page_specific_crop() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let images: Vec<_> = (1..=4)
        .map(|id| {
            let image =
                image::GrayImage::from_fn(20, 10, |x, y| image::Luma([(x + y * 20 + id) as u8]));
            image.save(root.join(format!("{id}.png"))).unwrap();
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
            "--rotate-backs",
            "--page-region",
            "2=0,0,0.5,1",
            "--select-pages",
            "2-4",
            "--move-pages",
            "2",
            "--move-to",
            "before:1",
            "-o",
            "edited.tiff",
        ],
        b"",
    );
    let result = ImportBatch::from_paths(vec![root.join("edited.tiff")]);
    assert_eq!(result.pages.len(), 3);
    let back = image::imageops::rotate180(&images[1]);
    for (page, expected) in result.pages.iter().zip([
        images[2].clone(),
        image::imageops::crop_imm(&back, 0, 0, 10, 10).to_image(),
        image::imageops::rotate180(&images[3]),
    ]) {
        assert_eq!(page.render().unwrap().to_luma8(), expected);
    }
}

#[test]
fn the_cover_and_unpaired_front_survive_a_selected_duplex_run() {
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
            "-o",
            "stack.tiff",
        ],
        b"",
    );
    let pages = ["stack.tiff", "--rotate-selected-backs", "4,2-3,3"];
    success(
        root,
        &[&["convert"][..], &pages, &["-o", "out.tiff"]].concat(),
        b"",
    );
    let input = ImportBatch::from_paths(vec![root.join("stack.tiff")]);
    let output = ImportBatch::from_paths(vec![root.join("out.tiff")]);
    assert_eq!(output.pages.len(), 4);
    for (i, page) in output.pages.iter().enumerate() {
        let raw = input.pages[i].render().unwrap();
        let expected = if i == 2 { raw.rotate180() } else { raw };
        assert!(page.render().unwrap() == expected, "page {}", i + 1);
    }
    let text = run(
        root,
        &[
            &["read"][..],
            &pages,
            &["--select-pages", "3", "--region", "0.5,0,1,1"],
        ]
        .concat(),
        b"",
    );
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    assert!(String::from_utf8(text.stdout).unwrap().contains("42871"));
}

#[test]
fn a_missing_or_conflicting_duplex_list_never_writes_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    image::GrayImage::new(8, 6)
        .save(root.join("page.png"))
        .unwrap();
    let base = [
        "convert",
        "page.png",
        "page.png",
        "-o",
        "out.tiff",
        "--rotate-selected-backs",
    ];
    for invalid in [&["1-3"][..], &["1-2", "--rotate-backs"]] {
        let result = run(root, &[&base[..], invalid].concat(), b"");
        assert!(!result.status.success());
        assert!(!root.join("out.tiff").exists());
    }
}

#[test]
fn invalid_sources_fail_before_a_page_or_a_destination_is_created() {
    let dir = tempfile::tempdir().unwrap();
    for source in ["adf", "platen"] {
        let result = run(
            dir.path(),
            &[
                "scan",
                "--device",
                "sample",
                "--source",
                source,
                "--rotate-backs",
                "--progress",
                "-o",
                "out.pdf",
            ],
            b"",
        );
        assert!(!result.status.success());
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(message.contains("duplex feeder"), "{message}");
        assert!(!message.contains("Received side"));
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn reading_only_the_back_uses_the_same_frame_as_conversion() {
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
            "-o",
            "input.tiff",
        ],
        b"",
    );
    let args = ["input.tiff", "--select-pages", "2", "--region", "0.5,0,1,1"];
    let result = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .current_dir(root)
        .env("SCANNA_READ_ROTATE_BACKS", "true")
        .arg("read")
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("42871"), "{text}");
    let result = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .current_dir(root)
        .env("SCANNA_ROTATE_BACKS", "true")
        .arg("convert")
        .args(args)
        .args(["-o", "back.txt"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let saved = fs::read_to_string(root.join("back.txt")).unwrap();
    assert_eq!(
        saved.split_whitespace().collect::<Vec<_>>(),
        text.split_whitespace().collect::<Vec<_>>()
    );
}
