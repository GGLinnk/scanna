use super::{fs, run, success};

#[test]
fn convert_moves_page_ranges_after_selection_and_before_processing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for number in 1..=6 {
        image::GrayImage::from_pixel(20 + number, 16, image::Luma([number as u8]))
            .save(root.join(format!("{number}.png")))
            .unwrap();
    }
    success(
        root,
        &[
            "convert",
            "2.png",
            "3.png",
            "4.png",
            "5.png",
            "-o",
            "book.tiff",
        ],
        b"",
    );
    for (destination, expected) in [
        ("earlier", [1, 4, 5, 3, 6]),
        ("later", [3, 1, 6, 4, 5]),
        ("before:2", [1, 4, 5, 3, 6]),
        ("after:5", [3, 6, 1, 4, 5]),
        ("after:4", [1, 3, 4, 5, 6]),
    ] {
        success(
            root,
            &[
                "convert",
                "1.png",
                "book.tiff",
                "6.png",
                "--select-pages",
                "1, 3-6",
                "--move-pages",
                "3-4, 1, 3",
                "--move-to",
                destination,
                "--rotate",
                "90",
                "-o",
                "result.tiff",
            ],
            b"",
        );
        let result = scanna::ImportBatch::from_paths(vec![root.join("result.tiff")]);
        assert!(result.failures.is_empty());
        assert_eq!(
            result
                .pages
                .iter()
                .map(scanna::Page::dimensions)
                .collect::<Vec<_>>(),
            expected.map(|number| [16, 20 + number]),
            "{destination}"
        );
    }
}

#[test]
fn invalid_moves_leave_existing_documents_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    image::GrayImage::new(8, 8)
        .save(root.join("page.png"))
        .unwrap();
    let output = root.join("original.pdf");
    fs::write(&output, b"saved document").unwrap();
    for (options, code) in [
        (&["--move-pages", "1"][..], 2),
        (&["--move-to", "later"], 2),
        (&["--move-pages", "1", "--move-to", "before:0"], 2),
        (&["--move-pages", "1", "--move-to", "before:+1"], 2),
        (&["--move-pages", "1", "--move-to", "after:"], 2),
        (&["--move-pages", "1", "--move-to", "after:1:2"], 2),
        (
            &[
                "--move-pages",
                "1",
                "--move-to",
                "after:18446744073709551616",
            ],
            2,
        ),
        (&["--move-pages", "0", "--move-to", "earlier"], 2),
        (&["--move-pages", "1", "--move-to", "before:3"], 1),
        (&["--move-pages", "1,3", "--move-to", "later"], 1),
        (
            &[
                "--select-pages",
                "2",
                "--move-pages",
                "1",
                "--move-to",
                "after:2",
            ],
            1,
        ),
    ] {
        let mut args = vec!["convert", "page.png", "page.png", "-o", "original.pdf"];
        args.extend_from_slice(options);
        let result = run(root, &args, b"");
        assert_eq!(
            result.status.code(),
            Some(code),
            "{args:?} {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(fs::read(&output).unwrap(), b"saved document");
    }
}
