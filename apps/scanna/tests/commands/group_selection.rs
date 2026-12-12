use super::{fs, run, success};
use scanna::{ImportBatch, Page};
use std::path::Path;

fn inputs(root: &Path) {
    for number in 1..=4 {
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
fn input_group_filtering_precedes_moving_and_cropping() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    inputs(root);
    let source = fs::read(root.join("book.tiff")).unwrap();
    success(
        root,
        &[
            "convert",
            "book.tiff",
            "4.png",
            "--input-group",
            "A, Paris",
            "--input-group",
            "a, paris",
            "--input-group",
            "A, Paris",
            "--input-group",
            "A, Paris",
            "--select-pages",
            "1-3",
            "--select-group",
            "A, Paris",
            "--move-pages",
            "2",
            "--move-to",
            "earlier",
            "--region",
            "0,0,1,0.5",
            "--region",
            "0,0.5,1,1",
            "-o",
            "selected.tiff",
        ],
        b"",
    );
    assert_eq!(
        sizes(&root.join("selected.tiff")),
        [[23, 8], [23, 8], [21, 8], [21, 8]]
    );
    assert_eq!(fs::read(root.join("book.tiff")).unwrap(), source);
}

#[test]
fn input_groups_follow_original_pages_to_separate_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    inputs(root);
    success(
        root,
        &[
            "convert",
            "book.tiff",
            "--input-group",
            "A",
            "--input-group",
            "B",
            "--input-group",
            "A",
            "--move-pages",
            "3",
            "--move-to",
            "before:1",
            "--folder",
            "out",
            "--format",
            "tiff",
            "--name",
            "{group}",
        ],
        b"",
    );
    assert_eq!(sizes(&root.join("out/A.tiff")), [[23, 16], [21, 16]]);
    assert_eq!(sizes(&root.join("out/B.tiff")), [[22, 16]]);
}

#[test]
fn invalid_input_groups_never_expand_a_selection_or_replace_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    inputs(root);
    let original = fs::read(root.join("book.tiff")).unwrap();
    for args in [
        vec!["--select-group", "A"],
        vec!["--input-group", "A"],
        vec![
            "--input-group",
            "A",
            "--input-group",
            "B",
            "--input-group",
            "A",
            "--select-group",
            "a",
        ],
        vec![
            "--input-group",
            "A",
            "--input-group",
            "B",
            "--input-group",
            "A",
            "--select-group",
            "A",
            "--select-pages",
            "2",
        ],
    ] {
        let mut command = vec!["convert", "book.tiff", "-o", "book.tiff"];
        command.extend(args);
        let result = run(root, &command, b"");
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr)
                .to_lowercase()
                .contains("group")
        );
        assert_eq!(fs::read(root.join("book.tiff")).unwrap(), original);
    }
}

#[test]
fn duplex_groups_keep_face_order_after_removing_each_blank_region() {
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
            "--dpi",
            "150",
            "--region",
            "0,0,0.5,1",
            "--region",
            "0.75,0.75,1,1",
            "--skip-blank=true",
            "--groups",
            "Front,Back,Front,Back",
            "--folder",
            "out",
            "--format",
            "tiff",
            "--name",
            "{group}",
        ],
        b"",
    );
    for (group, indices) in [("Front", [1, 3]), ("Back", [2, 4])] {
        let batch = ImportBatch::from_paths(vec![root.join(format!("out/{group}.tiff"))]);
        assert!(batch.failures.is_empty());
        assert_eq!(batch.pages.len(), 2);
        for (page, index) in batch.pages.iter().zip(indices) {
            let image = page.render().unwrap().into_rgb8();
            assert_eq!(image.dimensions(), (660, 820));
            for stripe in 0..4 {
                let mark = image.get_pixel(130 + stripe * 96, 662);
                assert_eq!(
                    mark.0 == [22, 102, 168],
                    stripe < index,
                    "{group} face {index}"
                );
            }
        }
    }
}

#[test]
fn book_spread_keeps_odd_center_pixels_and_rotates_each_half_separately() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let image = image::RgbImage::from_fn(81, 65, |x, y| image::Rgb([x as u8, y as u8, 41]));
    image.save(root.join("spread.png")).unwrap();
    let original = fs::read(root.join("spread.png")).unwrap();
    success(
        root,
        &[
            "convert",
            "spread.png",
            "--book-spread",
            "--rotate",
            "270",
            "-o",
            "pair.tiff",
        ],
        b"",
    );
    let batch = ImportBatch::from_paths(vec![root.join("pair.tiff")]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages.len(), 2);
    for (view, (x, width)) in batch.pages.iter().zip([(0, 41), (41, 40)]) {
        let half = image::imageops::crop_imm(&image, x, 0, width, 65).to_image();
        assert_eq!(
            view.render().unwrap().into_rgb8(),
            image::imageops::rotate270(&half)
        );
    }
    let before = fs::read(root.join("pair.tiff")).unwrap();
    let result = run(
        root,
        &[
            "convert",
            "spread.png",
            "--book-spread",
            "--region",
            "0,0,1,1",
            "-o",
            "pair.tiff",
        ],
        b"",
    );
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(fs::read(root.join("pair.tiff")).unwrap(), before);
    assert_eq!(fs::read(root.join("spread.png")).unwrap(), original);
}

#[test]
fn book_spread_uses_each_page_number_once_in_a_manual_series() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "2",
            "--book-spread",
            "--groups",
            "First,First,Second,Second",
            "--folder",
            "grouped",
            "--name",
            "{group}",
            "--format",
            "tiff",
        ],
        b"\n",
    );
    for name in ["First", "Second"] {
        assert_eq!(
            sizes(&root.join(format!("grouped/{name}.tiff"))),
            [[660, 820]; 2]
        );
    }
}

#[test]
fn page_regions_use_original_input_numbers_across_group_filters_and_moves() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    inputs(root);
    let source = fs::read(root.join("book.tiff")).unwrap();
    success(
        root,
        &[
            "convert",
            "book.tiff",
            "4.png",
            "--input-group",
            "Book",
            "--input-group",
            "Skip",
            "--input-group",
            "Book",
            "--input-group",
            "Book",
            "--book-spread",
            "--page-region",
            "3=0.75,0,1,1",
            "--page-region",
            "1=0,0,1,1",
            "--page-region",
            "3=0,0,0.5,1",
            "--select-group",
            "Book",
            "--move-pages",
            "2",
            "--move-to",
            "earlier",
            "--rotate",
            "90",
            "-o",
            "framed.tiff",
        ],
        b"",
    );
    let path = root.join("framed.tiff");
    assert_eq!(
        sizes(&path),
        [[16, 6], [16, 12], [16, 21], [16, 12], [16, 12]]
    );
    let output = ImportBatch::from_paths(vec![path]);
    for (view, input) in output.pages.iter().zip([3, 3, 1, 4, 4]) {
        assert!(
            view.render()
                .unwrap()
                .into_luma8()
                .pixels()
                .all(|pixel| pixel[0] == input)
        );
    }
    assert_eq!(fs::read(root.join("book.tiff")).unwrap(), source);
}

#[test]
fn invalid_page_regions_cannot_replace_the_destination_or_leave_partial_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    inputs(root);
    fs::write(root.join("kept.tiff"), b"keep").unwrap();
    for invalid in [
        "4=0,0,1,1",
        "3=0,0,2,1",
        "2=0,0,0,1",
        "0=0,0,1,1",
        "2",
        "1=0,0,NaN,1",
    ] {
        let result = run(
            root,
            &[
                "convert",
                "book.tiff",
                "--select-pages",
                "1",
                "--page-region",
                "1=0,0,0.5,1",
                "--page-region",
                invalid,
                "-o",
                "kept.tiff",
            ],
            b"",
        );
        assert!(!result.status.success(), "{invalid}");
        assert_eq!(fs::read(root.join("kept.tiff")).unwrap(), b"keep");
        assert_eq!(root.read_dir().unwrap().count(), 6);
    }
}

#[test]
fn reading_areas_emits_one_layer_per_crop_including_blank_views() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("letter.png"),
        include_bytes!("../../../../crates/scanna/assets/sample.png"),
    )
    .unwrap();
    let result = run(
        root,
        &[
            "read",
            "letter.png",
            "letter.png",
            "letter.png",
            "--select-pages",
            "2,3",
            "--book-spread",
            "--page-region",
            "2=0.75,0,1,1",
            "--page-region",
            "2=0,0,0.5,0.3",
            "--rotate",
            "90",
            "--json",
        ],
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let layers: Vec<scanna::TextLayer> = std::str::from_utf8(&result.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(layers.len(), 4);
    assert!(layers[0].text().is_empty() && layers[3].text().is_empty());
    assert!(layers[1].text().contains("Scanna"), "{}", layers[1].text());
    assert!(!layers[1].text().contains("42871"));
    assert!(layers[2].text().contains("42871"));
    for layer in &layers[1..3] {
        assert_eq!(layer.turns, 3);
        for word in layer.lines.iter().flatten() {
            assert!(word.bounds.iter().all(|edge| (0.0..=1.0).contains(edge)));
        }
    }
}

#[test]
fn invalid_read_requests_emit_no_prefix_of_an_earlier_page() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    inputs(root);
    for extra in [
        vec!["--page-region", "4=0,0,1,1"],
        vec!["--region", "0,0,0.5,1", "--book-spread"],
        vec!["--region", "0,0,0.5,1", "--region", "0.5,0,0.25,1"],
        vec!["--select-pages", "1,4"],
        vec!["--rotate", "89"],
    ] {
        let mut args = vec!["read", "book.tiff", "--engine", "block", "--json"];
        args.extend(extra);
        let result = run(root, &args, b"");
        assert!(
            !result.status.success() && result.stdout.is_empty(),
            "{args:?}"
        );
    }
}
