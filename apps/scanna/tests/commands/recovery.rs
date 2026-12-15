use super::run;
use lopdf::{Document, LoadOptions};
use std::{fs, path::Path};

fn profile(root: &Path) {
    let absent = root.join("removed-reader.exe");
    let settings = serde_json::json!({"profiles":{
        "Reader": {"export":{"recognition":{"provider":"Tesseract","tesseract":absent}}},
        "Program": {"export":{"after_save":absent}}
    }});
    fs::write(root.join("profiles.json"), settings.to_string()).unwrap();
}

fn check_failure(root: &Path, args: &[&str], input: &[u8]) -> String {
    let prefix = ["--config", "profiles.json", "scan", "--device", "sample"];
    let result = run(root, &[&prefix[..], args].concat(), input);
    let log = String::from_utf8_lossy(&result.stderr).into_owned();
    assert!(!result.status.success(), "{args:?} unexpectedly succeeded");
    assert!(!log.contains("fixture-password"));
    assert!(!String::from_utf8_lossy(&result.stdout).contains("fixture-password"));
    log
}

fn encrypted_count(file: &Path) -> usize {
    let bytes = fs::read(file).unwrap();
    let mut locked = Document::load_mem(&bytes).unwrap();
    assert!(locked.is_encrypted());
    assert!(locked.decrypt("other").is_err());
    let pdf =
        Document::load_mem_with_options(&bytes, LoadOptions::with_password("fixture-password"))
            .unwrap();
    pdf.get_pages().len()
}

#[test]
fn a_reader_failure_keeps_both_faces_encrypted_and_the_original_untouched() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    profile(root);
    for name in ["book.pdf", "book.recovered-1.pdf"] {
        fs::write(root.join(name), b"previous").unwrap();
    }
    let log = check_failure(
        root,
        &[
            "--profile",
            "Reader",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--ocr",
            "--password-stdin",
            "-o",
            "book.pdf",
        ],
        b"fixture-password\n",
    );
    assert!(
        log.contains("book.recovered-2.pdf")
            && log.contains("Recovered 2")
            && log.contains("reader failed"),
        "{log}"
    );
    for name in ["book.pdf", "book.recovered-1.pdf"] {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"previous");
    }
    assert_eq!(encrypted_count(&root.join("book.recovered-2.pdf")), 2);
    assert_eq!(root.read_dir().unwrap().count(), 4);
}

#[test]
fn a_blocked_subfolder_recovers_one_feeder_batch_and_stops_before_the_next() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let destination = root.join("out");
    fs::create_dir(&destination).unwrap();
    fs::write(destination.join("blocked"), b"previous").unwrap();
    let log = check_failure(
        root,
        &[
            "--folder",
            "out",
            "--name",
            "blocked/Book",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--batches",
            "2",
            "--max-pages",
            "1",
            "--password-stdin",
        ],
        b"fixture-password\n",
    );
    assert!(log.contains("Recovered 2 completed pages"), "{log}");
    assert_eq!(destination.read_dir().unwrap().count(), 3);
    for name in ["Recovered 0001.pdf", "Recovered 0002.pdf"] {
        assert_eq!(encrypted_count(&destination.join(name)), 1);
    }
    assert_eq!(fs::read(destination.join("blocked")).unwrap(), b"previous");
}

#[test]
fn an_image_target_cannot_discard_extra_regions_or_overwrite_the_target() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    fs::write(root.join("zones.png"), b"old image").unwrap();
    let log = check_failure(
        root,
        &[
            "--region",
            "0,0,0.25,1",
            "--region",
            "0.25,0,1,1",
            "-o",
            "zones.png",
        ],
        b"",
    );
    assert!(
        log.contains("Select one page") && log.contains("zones.recovered-2.png"),
        "{log}"
    );
    assert_eq!(fs::read(root.join("zones.png")).unwrap(), b"old image");
    for (number, width) in [(1, 330), (2, 990)] {
        let path = root.join(format!("zones.recovered-{number}.png"));
        assert_eq!(image::image_dimensions(path).unwrap(), (width, 820));
    }
}

#[test]
fn a_failed_later_region_keeps_only_the_finished_crop() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let log = check_failure(
        root,
        &[
            "--region",
            "0,0,0.9,1",
            "--region",
            "0.9,0,1,1",
            "--crop",
            "0,0,500,500",
            "-o",
            "crop.png",
        ],
        b"",
    );
    assert!(
        log.contains("Scan incomplete") && log.contains("Recovered 1 page"),
        "{log}"
    );
    assert_eq!(
        image::image_dimensions(root.join("crop.png")).unwrap(),
        (500, 500)
    );
    assert_eq!(root.read_dir().unwrap().count(), 1);
}

#[test]
fn invalid_filenames_identify_the_field_before_opening_a_source() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    fs::write(root.join("previous.pdf"), b"keep").unwrap();
    for (name, reason) in [
        ("Été/{groups}", "Unknown filename field {groups}"),
        ("{counter:13}", "Use 1 to 12 digits"),
        ("{date:%Y/%m}", "outside the braces"),
        ("a/../Scan", "part 2"),
    ] {
        for args in [
            &[
                "scan",
                "--device",
                "file:missing",
                "--folder",
                ".",
                "--name",
                name,
            ][..],
            &["convert", "missing.png", "--folder", ".", "--name", name][..],
        ] {
            let result = run(root, args, b"");
            let message = String::from_utf8_lossy(&result.stderr);
            assert!(!result.status.success());
            assert!(message.contains(reason), "{name} {message}");
            assert!(!message.contains("missing"), "{message}");
            assert_eq!(fs::read(root.join("previous.pdf")).unwrap(), b"keep");
            assert_eq!(root.read_dir().unwrap().count(), 1);
        }
    }
}

#[test]
fn missing_destinations_fail_before_scanner_discovery() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    fs::write(root.join("blocked"), b"file").unwrap();
    for (flag, path) in [("-o", "missing/book.pdf"), ("--folder", "blocked/child")] {
        let result = run(root, &["scan", "--device", "file:missing", flag, path], b"");
        assert!(!result.status.success());
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(message.contains("output directory"), "{message}");
    }
    assert_eq!(root.read_dir().unwrap().count(), 1);
}

#[test]
fn a_completed_export_does_not_get_a_second_copy_after_a_program_error() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    profile(root);
    let log = check_failure(root, &["--profile", "Program", "-o", "book.pdf"], b"");
    assert!(
        log.contains("post-save program failed") && !log.contains("Recovered"),
        "{log}"
    );
    assert_eq!(
        Document::load(root.join("book.pdf"))
            .unwrap()
            .get_pages()
            .len(),
        1
    );
    assert_eq!(root.read_dir().unwrap().count(), 2);
}

#[test]
fn a_failed_conversion_does_not_create_scan_recovery_files() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    profile(root);
    image::RgbImage::new(23, 33)
        .save(root.join("source.png"))
        .unwrap();
    let result = run(
        root,
        &[
            "--config",
            "profiles.json",
            "convert",
            "source.png",
            "--profile",
            "Reader",
            "--ocr",
            "-o",
            "out.pdf",
        ],
        b"",
    );
    assert!(!result.status.success());
    assert_eq!(root.read_dir().unwrap().count(), 2);
}

#[test]
fn a_late_area_error_recovers_completed_crops_without_replacing_the_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("source.tiff");
    let pages = [120, 110, 30].map(|width| {
        let mut page =
            scanna::Page::from_image(image::DynamicImage::new_luma8(width, 70), "Scan".into())
                .unwrap();
        page.set_dpi(Some([254., 254.]));
        page
    });
    scanna::ExportFormat::Tiff.write_new(&pages, &path).unwrap();
    let original = fs::read(&path).unwrap();
    fs::write(root.join("book.pdf"), b"previous").unwrap();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            &format!("file:{}", path.display()),
            "--scan-area",
            "1,0,9,6",
            "--region",
            "0,0,0.25,1",
            "--region",
            "0.25,0,1,1",
            "--series",
            "2",
            "--password-stdin",
            "-o",
            "book.pdf",
        ],
        b"fixture-password\n",
    );
    let log = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(1));
    assert!(
        log.contains("Recovered 4 pages") && log.contains("scan area"),
        "{log}"
    );
    assert_eq!(encrypted_count(&root.join("book.recovered-1.pdf")), 4);
    assert_eq!(fs::read(root.join("book.pdf")).unwrap(), b"previous");
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(root.read_dir().unwrap().count(), 3);
}

#[test]
fn an_incomplete_transfer_never_launches_the_profile_program() {
    for grouped in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        profile(root);
        let mut args = vec![
            "--profile",
            "Program",
            "--series",
            "2",
            "--region",
            "0,0,0.5,1",
            "--region",
            "0.5,0,1,1",
            "--password-stdin",
        ];
        if grouped {
            args.extend([
                "--groups",
                "Front,Back,Front,Back",
                "--folder",
                "out",
                "--name",
                "{group}",
            ]);
        } else {
            args.extend(["-o", "pair.pdf"]);
        }
        let log = check_failure(root, &args, b"fixture-password\n\xff\n");
        assert!(
            log.contains("Recovered 2 pages") && !log.contains("post-save"),
            "{log}"
        );
        if grouped {
            assert_eq!(encrypted_count(&root.join("out/Front.pdf")), 1);
            assert_eq!(encrypted_count(&root.join("out/Back.pdf")), 1);
            assert_eq!(root.join("out").read_dir().unwrap().count(), 2);
        } else {
            assert_eq!(encrypted_count(&root.join("pair.pdf")), 2);
        }
    }
}

#[test]
fn a_stopped_export_names_the_encrypted_files_and_recovers_both_groups() {
    let sandbox = tempfile::tempdir().unwrap();
    let root = sandbox.path();
    let folder = root.join("out");
    fs::create_dir_all(folder.join("North")).unwrap();
    fs::write(folder.join("North/Scan 01.pdf"), b"original").unwrap();
    fs::write(folder.join("South"), b"blocked").unwrap();
    let log = check_failure(
        root,
        &[
            "--series",
            "2",
            "--groups",
            "North,South",
            "--folder",
            "out",
            "--name",
            "{group}/Scan {counter:02}",
            "--password-stdin",
        ],
        b"fixture-password\n\n",
    )
    .replace('\\', "/");
    for message in [
        "Saved before failure at out/North/Scan 02.pdf",
        "Could not save out/South/Scan 01.pdf",
        "Recovered scan at out/Recovered 0001.pdf",
    ] {
        assert_eq!(log.matches(message).count(), 1, "{log}");
    }
    assert_eq!(encrypted_count(&folder.join("North/Scan 02.pdf")), 1);
    assert_eq!(encrypted_count(&folder.join("Recovered 0001.pdf")), 2);
    assert_eq!(
        fs::read(folder.join("North/Scan 01.pdf")).unwrap(),
        b"original"
    );
    assert_eq!(fs::read(folder.join("South")).unwrap(), b"blocked");
}

#[test]
fn numbered_exports_report_the_actual_path_and_keep_encryption() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    for file in ["book.pdf", "book (2).pdf"] {
        fs::write(root.join(file), b"previous").unwrap();
    }
    let scan = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--keep-both",
            "-o",
            "book.pdf",
            "--password-stdin",
        ],
        b"fixture-password\n",
    );
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&scan.stdout).trim(), "book (3).pdf");
    assert_eq!(encrypted_count(&root.join("book (3).pdf")), 1);
    image::DynamicImage::new_luma8(8, 8)
        .save(root.join("input.png"))
        .unwrap();
    for (command, saved) in [
        (
            vec!["convert", "--keep-both", "-o", "book.pdf", "input.png"],
            "book (4).pdf",
        ),
        (
            vec!["--keep-both", "--export", "book.pdf", "input.png"],
            "book (5).pdf",
        ),
    ] {
        let result = run(root, &command, b"");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), saved);
        assert_eq!(
            Document::load(root.join(saved)).unwrap().get_pages().len(),
            1
        );
    }
    for args in [
        vec!["--no-clobber", "--export", "book.pdf", "input.png"],
        vec![
            "convert",
            "--no-clobber",
            "--keep-both",
            "-o",
            "book.pdf",
            "input.png",
        ],
        vec![
            "--no-clobber",
            "--keep-both",
            "--export",
            "book.pdf",
            "input.png",
        ],
    ] {
        assert!(!run(root, &args, b"").status.success());
    }
    for file in ["book.pdf", "book (2).pdf"] {
        assert_eq!(fs::read(root.join(file)).unwrap(), b"previous");
    }
    assert_eq!(root.read_dir().unwrap().count(), 6);
}
