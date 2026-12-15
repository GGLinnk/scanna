//! Launches the compiled binary in an isolated output directory without a desktop or device.

#[path = "commands/airscan.rs"]
mod airscan;
#[path = "commands/blank_backs.rs"]
mod blank_backs;
#[path = "commands/corrections.rs"]
mod corrections;
#[path = "commands/depth.rs"]
mod depth;
#[path = "commands/duplex_back.rs"]
mod duplex_back;
#[path = "commands/group_selection.rs"]
mod group_selection;
#[path = "commands/histogram.rs"]
mod histogram;
#[path = "commands/jpeg_xl.rs"]
mod jpeg_xl;
#[path = "commands/ocr_languages.rs"]
mod ocr_languages;
#[path = "commands/page_copies.rs"]
mod page_copies;
#[path = "commands/page_rotation.rs"]
mod page_rotation;
#[path = "commands/placement.rs"]
mod placement;
#[path = "commands/print_preview.rs"]
mod print_preview;
#[path = "commands/progress.rs"]
mod progress;
#[path = "commands/recovery.rs"]
mod recovery;
#[path = "commands/reordering.rs"]
mod reordering;
#[path = "commands/scan_area.rs"]
mod scan_area;
#[path = "commands/scan_limits.rs"]
mod scan_limits;
#[path = "commands/series_groups.rs"]
mod series_groups;
#[path = "fixtures/airscan.rs"]
mod service;
mod support;
#[path = "commands/tiff_groups.rs"]
mod tiff_groups;

use std::{
    fs,
    io::Write,
    path::Path,
    process::{Output, Stdio},
};

fn run(dir: &Path, arguments: &[&str], input: &[u8]) -> Output {
    let mut child = support::client()
        .current_dir(dir)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn success(dir: &Path, arguments: &[&str], input: &[u8]) {
    let result = run(dir, arguments, input);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn automatic_pdf_quality_overrides_a_profile_without_changing_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let config = br#"{"profiles":{"Book":{"export":{"jpeg_quality":74}}}}"#;
    fs::write(root.join("settings.json"), config).unwrap();
    let image = image::GrayImage::from_fn(19, 7, |x, y| image::Luma([(x + y) as u8]));
    image.save(root.join("page.png")).unwrap();
    let base = [
        "--config",
        "settings.json",
        "convert",
        "page.png",
        "--profile",
        "Book",
    ];
    for (name, flags, depth, filter) in [
        ("saved.pdf", &[][..], 8, "DCTDecode"),
        ("auto.pdf", &["--quality", "auto"], 8, "FlateDecode"),
        (
            "ink.pdf",
            &["--quality", "auto", "--tone", "document"],
            1,
            "FlateDecode",
        ),
        (
            "manual.pdf",
            &["--tone", "document", "--quality", "100"],
            8,
            "DCTDecode",
        ),
    ] {
        let args = [&base[..], flags, &["-o", name]].concat();
        success(root, &args, b"");
        let pdf = lopdf::Document::load(root.join(name)).unwrap();
        let photos = pdf.get_page_images(pdf.get_pages()[&1]).unwrap();
        assert_eq!(photos[0].bits_per_component, Some(depth));
        assert_eq!(photos[0].filters.as_ref().unwrap(), &[filter]);
    }
    for bad in ["0", "101", "automatic", ""] {
        let args = [&base[..], &["--quality", bad, "-o", "invalid.pdf"]].concat();
        assert!(!run(root, &args, b"").status.success());
        assert!(!root.join("invalid.pdf").exists());
    }
    assert_eq!(fs::read(root.join("settings.json")).unwrap(), config);
}

#[test]
fn convert_selects_input_pages_across_files_in_document_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for number in 1..=5 {
        image::RgbImage::from_pixel(20 + number, 16, image::Rgb([14, 80, 120]))
            .save(root.join(format!("{number}.png")))
            .unwrap();
    }
    success(
        root,
        &["convert", "2.png", "3.png", "4.png", "-o", "book.tiff"],
        b"",
    );
    success(
        root,
        &[
            "convert",
            "1.png",
            "book.tiff",
            "5.png",
            "--select-pages",
            "5, 1, 3-4, 3",
            "-o",
            "kept.tiff",
        ],
        b"",
    );
    let result = scanna::ImportBatch::from_paths(vec![root.join("kept.tiff")]);
    assert!(result.failures.is_empty());
    assert_eq!(
        result
            .pages
            .iter()
            .map(scanna::Page::dimensions)
            .collect::<Vec<_>>(),
        [[21, 16], [23, 16], [24, 16], [25, 16]]
    );
    success(
        root,
        &[
            "convert",
            "book.tiff",
            "--select-pages",
            "2",
            "--rotate",
            "90",
            "-o",
            "single.png",
        ],
        b"",
    );
    assert_eq!(
        image::image_dimensions(root.join("single.png")).unwrap(),
        (16, 23)
    );
    success(
        root,
        &[
            "convert",
            "book.tiff",
            "--select-pages",
            "3,1",
            "--groups",
            "Front,Back",
            "--folder",
            "out",
            "--name",
            "{group}",
            "--format",
            "png",
        ],
        b"",
    );
    assert_eq!(
        image::image_dimensions(root.join("out/Front.png")).unwrap(),
        (22, 16)
    );
    assert_eq!(
        image::image_dimensions(root.join("out/Back.png")).unwrap(),
        (24, 16)
    );
}

#[test]
fn invalid_page_lists_leave_existing_output_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    image::RgbImage::new(24, 20)
        .save(root.join("page.png"))
        .unwrap();
    let path = root.join("original.pdf");
    fs::write(&path, b"preserve").unwrap();
    for selection in ["", "0", "1,", "1-0", "2-1", "1, 3", "1-9999999999999999999"] {
        let reply = run(
            root,
            &[
                "convert",
                "page.png",
                "--select-pages",
                selection,
                "-o",
                "original.pdf",
            ],
            b"",
        );
        assert!(!reply.status.success(), "{selection:?}");
        assert_eq!(fs::read(&path).unwrap(), b"preserve");
    }
}

#[test]
fn declining_replacement_checks_the_destination_before_reading_any_input() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("scan.pdf");
    fs::write(&path, b"preserve").unwrap();
    for arguments in [
        vec![
            "scan",
            "--device",
            "file:missing.png",
            "-o",
            "scan.pdf",
            "--no-clobber",
        ],
        vec!["convert", "missing.png", "-o", "scan.pdf", "--no-clobber"],
    ] {
        let output = run(root.path(), &arguments, b"");
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Output already exists"));
        assert_eq!(fs::read(&path).unwrap(), b"preserve");
    }
    let arguments = [
        "scan",
        "--device",
        "sample",
        "-o",
        "new.pdf",
        "--no-clobber",
    ];
    success(root.path(), &arguments, b"");
    let bytes = fs::read(root.path().join("new.pdf")).unwrap();
    assert!(!run(root.path(), &arguments, b"").status.success());
    assert_eq!(fs::read(root.path().join("new.pdf")).unwrap(), bytes);
    assert_eq!(
        lopdf::Document::load_mem(&bytes).unwrap().get_pages().len(),
        1
    );
}

#[test]
fn manual_series_stops_at_q_and_keeps_each_region_in_order() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "5",
            "--region",
            "0,0,0.5,1",
            "--region",
            "0.5,0,1,1",
            "-o",
            "book.pdf",
        ],
        b"\nq\n",
    );
    let pdf = lopdf::Document::load(dir.path().join("book.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 4);
}

#[test]
fn an_early_finish_uses_only_the_groups_of_completed_pages() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "5",
            "--groups",
            "A,B,A,B,C",
            "--folder",
            "out",
            "--name",
            "{group}",
            "--password-stdin",
        ],
        b"synthetic\n\nq\n",
    );
    for name in ["A", "B"] {
        let bytes = fs::read(dir.path().join(format!("out/{name}.pdf"))).unwrap();
        let doc = lopdf::Document::load_mem_with_options(
            &bytes,
            lopdf::LoadOptions::with_password("synthetic"),
        )
        .unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }
    assert!(!dir.path().join("out/C.pdf").exists());
}

#[test]
fn a_completed_series_still_requires_exactly_one_group_per_page() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(
        dir.path(),
        &[
            "scan", "--device", "sample", "--series", "1", "--groups", "A,B", "--folder", "out",
            "--name", "{group}",
        ],
        b"",
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("one group name"));
    assert!(!dir.path().join("out/A.pdf").exists());
    let saved = lopdf::Document::load(dir.path().join("out/Recovered 0001.pdf")).unwrap();
    assert_eq!(saved.get_pages().len(), 1);
}

#[test]
fn grouping_an_interrupted_scan_preserves_the_password_and_the_previous_copy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("out")).unwrap();
    let previous = root.join("out/Recovered 0001.pdf");
    fs::write(&previous, b"earlier").unwrap();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "5",
            "--groups",
            "A",
            "--region",
            "0,0,0.5,1",
            "--region",
            "0.5,0,1,1",
            "--folder",
            "out",
            "--name",
            "{group}/Part",
            "--password-stdin",
        ],
        b"synthetic\n\xff\n",
    );
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(!result.status.success());
    assert!(
        log.contains("Scan incomplete") && log.contains("Recovered 0002.pdf"),
        "{log}"
    );
    assert!(
        log.contains("one group name") && !log.contains("synthetic"),
        "{log}"
    );
    assert!(result.stdout.is_empty());
    assert_eq!(fs::read(previous).unwrap(), b"earlier");
    assert_eq!(root.join("out").read_dir().unwrap().count(), 2);
    let bytes = fs::read(root.join("out/Recovered 0002.pdf")).unwrap();
    assert!(
        lopdf::Document::load_mem_with_options(&bytes, lopdf::LoadOptions::with_password("wrong"))
            .is_err()
    );
    let pdf = lopdf::Document::load_mem_with_options(
        &bytes,
        lopdf::LoadOptions::with_password("synthetic"),
    )
    .unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
}

#[test]
fn a_group_count_error_in_a_conversion_creates_no_recovery_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    image::RgbImage::new(44, 16)
        .save(root.join("source.png"))
        .unwrap();
    let result = run(
        root,
        &[
            "convert",
            "source.png",
            "--groups",
            "A,B",
            "--folder",
            "out",
            "--name",
            "{group}",
        ],
        b"",
    );
    assert!(!result.status.success());
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(log.contains("one group name") && !log.contains("Recovered"));
    assert!(!root.join("out").exists());
}

#[test]
fn a_bad_group_count_stops_repeated_feeding_after_the_first_batch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--batches",
            "2",
            "--groups",
            "Left,Right",
            "--folder",
            "out",
            "--name",
            "{group}",
            "--max-pages",
            "3",
        ],
        b"\n",
    );
    assert!(!result.status.success());
    assert_eq!(root.join("out").read_dir().unwrap().count(), 2);
    for (file, pages) in [("Recovered 0001.pdf", 3), ("Recovered 0002.pdf", 1)] {
        let pdf = lopdf::Document::load(root.join("out").join(file)).unwrap();
        assert_eq!(pdf.get_pages().len(), pages);
    }
}

#[test]
fn invalid_commands_never_advance_the_flatbed() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(
        dir.path(),
        &[
            "scan", "--device", "sample", "--series", "0", "-o", "one.pdf",
        ],
        b"wrong\np\nr\n \nq\n",
    );
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Unknown series command"));
    let pdf = lopdf::Document::load(dir.path().join("one.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
}

#[test]
fn the_timer_accepts_a_single_step_and_explicit_resume() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "0",
            "--interval",
            "40",
            "-o",
            "pair.pdf",
        ],
        b"p\n\nr\nq\n",
    );
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{log}");
    assert!(log.contains("Paused."));
    assert!(log.contains("Timer running."));
    let pdf = lopdf::Document::load(dir.path().join("pair.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
}

#[test]
fn a_repeated_feeder_can_be_finished_while_paused() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--batches",
            "3",
            "--interval",
            "2",
            "--folder",
            "out",
            "--name",
            "Batch {counter:02}",
        ],
        b"p\n\nq\n",
    );
    assert!(dir.path().join("out/Batch 01.pdf").is_file());
    assert!(dir.path().join("out/Batch 02.pdf").is_file());
    assert!(!dir.path().join("out/Batch 03.pdf").exists());
}

#[test]
fn interrupted_input_recovers_completed_pages_and_returns_failure() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "3",
            "--groups",
            "First,Second,Third",
            "--folder",
            "out",
            "--name",
            "{group}",
        ],
        b"\xff\n",
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Recovered 1 page"));
    let pdf = lopdf::Document::load(dir.path().join("out/First.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
    assert!(!dir.path().join("out/Second.pdf").exists());
}

#[test]
fn a_damaged_control_stream_preserves_the_original_and_earlier_recoveries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("book.pdf"), b"original").unwrap();
    fs::write(root.join("book.recovered-1.pdf"), b"earlier").unwrap();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "4",
            "--password-stdin",
            "-o",
            "book.pdf",
        ],
        b"synthetic\n\xff\n",
    );
    assert!(!result.status.success());
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(log.contains("book.recovered-2.pdf"), "{log}");
    assert!(!log.contains("synthetic"));
    assert_eq!(fs::read(root.join("book.pdf")).unwrap(), b"original");
    assert_eq!(
        fs::read(root.join("book.recovered-1.pdf")).unwrap(),
        b"earlier"
    );
    let bytes = fs::read(root.join("book.recovered-2.pdf")).unwrap();
    assert!(lopdf::Document::load_mem(&bytes).unwrap().is_encrypted());
    let pdf = lopdf::Document::load_mem_with_options(
        &bytes,
        lopdf::LoadOptions::with_password("synthetic"),
    )
    .unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
}

#[test]
fn stopping_at_end_of_input_preserves_all_regions_and_the_existing_document() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("book.pdf"), b"original").unwrap();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "0",
            "--region",
            "0,0,0.5,1",
            "--region",
            "0.5,0,1,1",
            "-o",
            "book.pdf",
        ],
        b"",
    );
    assert_eq!(fs::read(root.join("book.pdf")).unwrap(), b"original");
    let pdf = lopdf::Document::load(root.join("book.recovered-1.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
}

#[cfg(unix)]
#[test]
fn a_console_interrupt_exits_with_130_and_keeps_each_finished_job() {
    use std::io::{BufRead, BufReader};
    for (arguments, path, count) in [
        (&["--series", "2", "-o", "one.pdf"][..], "one.pdf", 1),
        (
            &[
                "--source",
                "duplex",
                "--batches",
                "2",
                "--folder",
                "out",
                "--name",
                "Batch {counter:02}",
            ],
            "out/Batch 01.pdf",
            4,
        ),
        (
            &[
                "--series",
                "2",
                "--region",
                "0,0,0.5,1",
                "--region",
                "0.5,0,1,1",
                "--groups",
                "A",
                "--folder",
                "out",
            ],
            "out/Recovered 0001.pdf",
            2,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut job = support::client();
        job.current_dir(dir.path())
            .args(["scan", "--device", "sample", "--interval", "5"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        job.args(arguments);
        let mut child = job.spawn().unwrap();
        let mut diagnostics = BufReader::new(child.stderr.take().unwrap());
        let mut line = String::new();
        diagnostics.read_line(&mut line).unwrap();
        assert!(line.contains("q to finish"), "{line}");
        assert!(
            std::process::Command::new("/bin/kill")
                .args(["-INT", &child.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(child.wait().unwrap().code(), Some(130));
        let pdf = lopdf::Document::load(dir.path().join(path)).unwrap();
        assert_eq!(pdf.get_pages().len(), count);
        assert!(!dir.path().join("out/Batch 02.pdf").exists());
    }
}

#[test]
fn timed_flatbed_acquisition_and_grouped_companions() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "2",
            "--interval",
            "1",
            "--groups",
            "One,Two",
            "--folder",
            "archive",
            "--name",
            "{group}/File {counter:02}",
            "--also",
            "png",
        ],
        b"",
    );
    for entry in ["One", "Two"] {
        let folder = dir.path().join("archive").join(entry);
        let pdf = lopdf::Document::load(folder.join("File 01.pdf")).unwrap();
        assert_eq!(pdf.get_pages().len(), 1);
        assert!(image::open(folder.join("File 01.png")).is_ok());
    }
}

#[test]
fn two_duplex_batches_write_two_independent_files() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--batches",
            "2",
            "--folder",
            "out",
            "--name",
            "Batch {counter:02}",
        ],
        b"",
    );
    for name in ["Batch 01.pdf", "Batch 02.pdf"] {
        let pdf = lopdf::Document::load(dir.path().join("out").join(name)).unwrap();
        assert_eq!(pdf.get_pages().len(), 4);
    }
}

#[test]
fn invalid_capture_protects_existing_output_and_a_password_is_not_logged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.pdf");
    fs::write(&path, b"existing").unwrap();
    let failed = run(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--dpi",
            "775",
            "-o",
            "report.pdf",
        ],
        b"",
    );
    assert!(!failed.status.success());
    assert_eq!(fs::read(&path).unwrap(), b"existing");
    let result = run(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--password-stdin",
            "-o",
            "report.pdf",
        ],
        b"test-only\n",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for output in [result.stdout, result.stderr] {
        assert!(!String::from_utf8_lossy(&output).contains("test-only"));
    }
    let mut pdf = lopdf::Document::load(&path).unwrap();
    assert!(pdf.is_encrypted());
    assert!(pdf.decrypt("wrong").is_err());
    let pdf = lopdf::Document::load_mem_with_options(
        &fs::read(path).unwrap(),
        lopdf::LoadOptions::with_password("test-only"),
    )
    .unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
}

#[test]
fn the_model_receives_only_the_turned_region() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/scanna/assets");
    let source = image::open(assets.join("sample.png")).unwrap();
    let expected = source.crop_imm(0, 0, 660, 820).rotate270();
    expected.save(root.join("expected.png")).unwrap();
    source.save(root.join("source.png")).unwrap();
    let model = assets.join("ocr/text-detection.onnx");
    let run_model = |name, extra: &[&str]| {
        let mut args = vec![
            "onnx",
            name,
            "--model",
            model.to_str().unwrap(),
            "--layout",
            "nchw",
            "--width",
            "128",
            "--height",
            "96",
            "--limit",
            "64",
        ];
        args.extend_from_slice(extra);
        let result = run(root, &args, b"");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
    };
    let crop = run_model("source.png", &["--region", "0,0,0.5,1", "--rotate", "270"]);
    assert_eq!(crop, run_model("expected.png", &[]));
    assert_ne!(crop, run_model("source.png", &["--rotate", "270"]));
}

#[test]
fn local_inference_and_word_coordinates_use_explicit_models() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/scanna/assets");
    let result = run(
        &root,
        &[
            "onnx",
            "sample.png",
            "--model",
            "ocr/text-detection.onnx",
            "--layout",
            "nchw",
            "--width",
            "128",
            "--height",
            "96",
            "--limit",
            "3",
        ],
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data[0]["values"].as_array().unwrap().len(), 3);
    let result = run(
        &root,
        &[
            "read",
            "sample.png",
            "--detection",
            "ocr/text-detection.onnx",
            "--recognition",
            "ocr/text-recognition.onnx",
            "--json",
        ],
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["turns"], 0);
    assert_eq!(data["lines"][0][0]["text"], "Scanna");
    assert_eq!(data["lines"][0][0]["bounds"].as_array().unwrap().len(), 4);
}

#[test]
fn local_language_selection_falls_back_and_invalid_parameters_do_not_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &["scan", "--device", "sample", "-o", "page.png"],
        b"",
    );
    let result = run(
        dir.path(),
        &["read", "page.png", "--engine", "auto", "--lang", "en-US"],
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8_lossy(&result.stdout)
            .to_lowercase()
            .contains("scanna")
    );
    for flags in [["--quality", "101"], ["--ocr-lang", "en_US"]] {
        let result = run(
            dir.path(),
            &[
                "convert",
                "page.png",
                "-o",
                "invalid.pdf",
                flags[0],
                flags[1],
            ],
            b"",
        );
        assert!(!result.status.success());
        assert!(!dir.path().join("invalid.pdf").exists());
    }
}

#[test]
fn maintenance_lists_then_runs_only_a_requested_sample_action() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(dir.path(), &["maintenance", "--device", "sample"], b"");
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8_lossy(&result.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["calibrate", "focus"]
    );
    success(
        dir.path(),
        &["maintenance", "--device", "sample", "focus"],
        b"",
    );
    assert!(
        !run(
            dir.path(),
            &["maintenance", "--device", "sample", "unsupported"],
            b""
        )
        .status
        .success()
    );
}

#[test]
fn isolated_profile_store_refuses_replacement_and_reports_corrupt_input() {
    let dir = tempfile::tempdir().unwrap();
    let init = ["--config", "book.json", "config", "--init"];
    success(dir.path(), &init, b"");
    let file = dir.path().join("book.json");
    let settings = br#"{"profiles":{"Book":{"group":"Archive"}},"active":"Book"}"#;
    fs::write(&file, settings).unwrap();
    assert!(!run(dir.path(), &init, b"").status.success());
    assert_eq!(fs::read(&file).unwrap(), settings);
    let status = ["--config", "book.json", "info", "--no-probe"];
    let result = run(dir.path(), &status, b"");
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["active"], "Book");
    assert_eq!(report["ok"], true);
    assert!(report["devices"].is_null());
    fs::write(&file, b"invalid").unwrap();
    let result = run(dir.path(), &status, b"");
    assert_eq!(result.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["ok"], false);
    assert!(report["error"].is_string());
}

#[test]
fn host_acquisition_publishes_one_json_record_and_never_replaces_files() {
    let dir = tempfile::tempdir().unwrap();
    let flags = [
        "plugin",
        "--config",
        "empty.json",
        "--no-probe",
        "--out",
        "test.pdf",
        "--source",
        "duplex",
    ];
    let result = run(dir.path(), &flags, b"");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["ok"], true);
    assert_eq!(report["device"], "scanna:sample");
    assert_eq!(report["pages"], 4);
    let output = dir.path().join("test.pdf");
    assert_eq!(report["bytes"], output.metadata().unwrap().len());
    assert_eq!(lopdf::Document::load(&output).unwrap().get_pages().len(), 4);
    let original = fs::read(&output).unwrap();
    let again = run(dir.path(), &flags, b"");
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(fs::read(output).unwrap(), original);
    let quiet = run(
        dir.path(),
        &["plugin", "--quiet", "--no-probe", "--config", "empty.json"],
        b"",
    );
    assert!(quiet.status.success());
    assert!(quiet.stdout.is_empty());
}

#[test]
fn color_profile_applies_before_export_and_bad_input_preserves_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path();
    image::RgbImage::from_pixel(8, 8, image::Rgb([7, 42, 141]))
        .save(folder.join("input.png"))
        .unwrap();
    let patches = br#"{"patches":[[[0,0,0],[0,0,0]],[[255,0,0],[0,0,255]],[[0,255,0],[0,255,0]],[[0,0,255],[255,0,0]]]}"#;
    fs::write(folder.join("patches.json"), patches).unwrap();
    let result = run(folder, &["color-profile", "patches.json"], b"");
    assert!(result.status.success());
    fs::write(folder.join("rgb.json"), result.stdout).unwrap();
    let flags = [
        "convert",
        "input.png",
        "--scanner-profile",
        "rgb.json",
        "-o",
        "output.png",
    ];
    success(folder, &flags, b"");
    let file = folder.join("output.png");
    assert_eq!(
        image::open(&file).unwrap().to_rgb8().get_pixel(0, 0).0,
        [141, 42, 7]
    );
    let saved = fs::read(&file).unwrap();
    fs::write(folder.join("rgb.json"), b"[[0,0,0,0],[0,0,0,0],[0,0,0,0]]").unwrap();
    assert!(!run(folder, &flags, b"").status.success());
    assert_eq!(fs::read(file).unwrap(), saved);
}

#[test]
fn scan_can_reuse_a_local_image_without_consulting_a_physical_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Folio #1.png");
    image::RgbImage::new(33, 17).save(&path).unwrap();
    let uri = format!("file:{}", path.display());
    success(
        dir.path(),
        &["scan", "--device", &uri, "--series", "2", "-o", "pair.pdf"],
        b"\n",
    );
    assert_eq!(
        lopdf::Document::load(dir.path().join("pair.pdf"))
            .unwrap()
            .get_pages()
            .len(),
        2
    );
}

#[test]
fn portable_archive_contains_the_executable_and_notices_without_local_settings() {
    let dir = tempfile::tempdir().unwrap();
    let flags = ["package", "-o", "portable.zip"];
    success(dir.path(), &flags, b"");
    let file = fs::File::open(dir.path().join("portable.zip")).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    assert_eq!(archive.len(), 6);
    for name in [
        "README.md",
        "LICENSE",
        "build.json",
        "OCR-NOTICE.txt",
        "Inter-OFL.txt",
    ] {
        assert!(archive.by_name(&format!("Scanna/{name}")).unwrap().size() > 0);
    }
    let mut license = Vec::new();
    std::io::Read::read_to_end(
        &mut archive.by_name("Scanna/LICENSE").unwrap(),
        &mut license,
    )
    .unwrap();
    assert_eq!(license, include_bytes!("../../../LICENSE"));
    let mut font_license = Vec::new();
    std::io::Read::read_to_end(
        &mut archive.by_name("Scanna/Inter-OFL.txt").unwrap(),
        &mut font_license,
    )
    .unwrap();
    assert_eq!(font_license, include_bytes!("../assets/inter/LICENSE.txt"));
    assert!(license.starts_with(b"MIT License"));
    let stem = if cfg!(feature = "desktop") {
        "scanna"
    } else {
        "scanna-cli"
    };
    let entry = format!("Scanna/{stem}{}", std::env::consts::EXE_SUFFIX);
    let manifest: serde_json::Value =
        serde_json::from_reader(archive.by_name("Scanna/build.json").unwrap()).unwrap();
    let binary = fs::read(env!("CARGO_BIN_EXE_scanna")).unwrap();
    use sha2::Digest;
    let hash = hex::encode(sha2::Sha256::digest(&binary));
    assert_eq!(manifest["binaries"][&entry]["sha256"], hash);
    assert_eq!(manifest["binaries"][&entry]["bytes"], binary.len());
    assert_eq!(archive.by_name(&entry).unwrap().size(), binary.len() as u64);
    assert!(!run(dir.path(), &flags, b"").status.success());
}

#[test]
fn acquisition_bounds_use_millimeters_before_normalized_split_regions() {
    let dir = tempfile::tempdir().unwrap();
    let bounds = [
        "scan",
        "--device",
        "sample",
        "--dpi",
        "150",
        "--scan-area",
        "5,7,50.8,25.4",
        "--region",
        "0.5,0,1,1",
        "-o",
        "right.png",
    ];
    success(dir.path(), &bounds, b"");
    assert_eq!(
        image::image_dimensions(dir.path().join("right.png")).unwrap(),
        (150, 150)
    );
    for dimension in ["0,0,0,100", "0,0,NaN,20", "250,120,400,300"] {
        let mut invalid = bounds;
        invalid[6] = dimension;
        assert!(!run(dir.path(), &invalid, b"").status.success());
    }
}

#[test]
fn per_job_switches_override_a_saved_profile_and_invalid_crops_do_not_replace_output() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    image::RgbImage::from_pixel(100, 50, image::Rgb([255; 3]))
        .save(path.join("blank.png"))
        .unwrap();
    fs::write(path.join("profile.json"), br#"{"profiles":{"Archive":{"cleanup":{"skip_blank":true,"sharpen":true,"auto_orient":true}}}}"#).unwrap();
    let flags = [
        "--config",
        "profile.json",
        "convert",
        "blank.png",
        "--profile",
        "Archive",
        "--skip-blank=false",
        "--auto-orient=false",
        "--sharpen=0",
        "--crop",
        "10,5,80,40",
        "--width",
        "20",
        "--height",
        "20",
        "-o",
        "fit.png",
    ];
    success(path, &flags, b"");
    let file = path.join("fit.png");
    assert_eq!(image::image_dimensions(&file).unwrap(), (20, 10));
    let bytes = fs::read(&file).unwrap();
    for crop in ["50,0,500,40", "10,10,0,10", "1,0,4294967295,1"] {
        let mut bad = flags;
        bad[10] = crop;
        assert!(!run(path, &bad, b"").status.success());
        assert_eq!(fs::read(&file).unwrap(), bytes);
    }
}

#[test]
fn feeder_limit_counts_faces_and_rejects_half_a_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let mut args = [
        "scan", "--device", "sample", "--source", "duplex", "--pages", "2", "-o", "pair.pdf",
    ];
    success(dir.path(), &args, b"");
    let pdf = lopdf::Document::load(dir.path().join("pair.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);

    args[6] = "3";
    args[8] = "never.pdf";
    assert!(!run(dir.path(), &args, b"").status.success());
    args[4] = "platen";
    assert!(!run(dir.path(), &args, b"").status.success());
    assert!(!dir.path().join("never.pdf").exists());

    args[4] = "duplex";
    args[6] = "0";
    args[8] = "whole.pdf";
    success(dir.path(), &args, b"");
    let pdf = lopdf::Document::load(dir.path().join("whole.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 4);
}

#[test]
fn print_settings_require_a_queue_and_valid_values_before_scanning() {
    let dir = tempfile::tempdir().unwrap();
    for settings in [
        ["--copies", "0"],
        ["--copies", "1000"],
        ["--copies", "2"],
        ["--orientation", "landscape"],
        ["--orientation", "sideways"],
    ] {
        let args = [
            "scan",
            "--device",
            "sample",
            settings[0],
            settings[1],
            "-o",
            "page.pdf",
        ];
        assert!(!run(dir.path(), &args, b"").status.success());
    }
    assert!(!dir.path().join("page.pdf").exists());
}

#[cfg(windows)]
#[test]
fn explicit_sane_ids_never_fall_back_to_wia_or_search_the_current_directory() {
    let dir = tempfile::tempdir().unwrap();
    let dll = dir.path().join("libsane-1.dll");
    fs::write(&dll, b"No native code").unwrap();
    for (path, message) in [
        (Path::new("libsane-1.dll"), "SCANNA_SANE_LIBRARY"),
        (dll.as_path(), "SANE_DEBUG_"),
    ] {
        let output = support::client()
            .current_dir(dir.path())
            .env("SCANNA_SANE_LIBRARY", path)
            .env("SANE_DEBUG_DLL", "3")
            .args([
                "plugin",
                "--config",
                "book.json",
                "--no-probe",
                "--device",
                "sane+test:0",
                "-o",
                "scan.pdf",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["backends"]["sane"], true);
        assert!(report["error"].as_str().unwrap().contains(message));
        assert!(!dir.path().join("scan.pdf").exists());
    }
}

#[test]
fn installed_ocr_pair_survives_failed_updates_and_detects_changed_copies() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/scanna/assets/ocr");
    let detector = assets.join("text-detection.onnx");
    let recognizer = assets.join("text-recognition.onnx");
    let config = ["--config", "book.json"];
    let command = |args: &[&str]| run(root, &[&config[..], args].concat(), b"");
    let status = ["ocr-model", "status"];
    assert!(!command(&status).status.success());
    let install = [
        "ocr-model",
        "install",
        "--detection",
        detector.to_str().unwrap(),
        "--recognition",
        recognizer.to_str().unwrap(),
    ];
    let installed = command(&install);
    assert!(
        installed.status.success(),
        "{}",
        String::from_utf8_lossy(&installed.stderr)
    );
    let pack: scanna::OcrPack = serde_json::from_slice(&installed.stdout).unwrap();
    assert_eq!(command(&status).stdout, installed.stdout);
    let mut invalid = install;
    invalid[3] = "bad.onnx";
    fs::write(root.join("bad.onnx"), b"invalid model").unwrap();
    assert!(!command(&invalid).status.success());
    assert_eq!(command(&status).stdout, installed.stdout);
    let scan = [
        "scan",
        "--device",
        "sample",
        "--source",
        "duplex",
        "--pages",
        "2",
        "--ocr",
        "--ocr-engine",
        "pack",
        "-o",
        "verified.pdf",
    ];
    let output = command(&scan);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let pdf = root.join("verified.pdf");
    assert_eq!(lopdf::Document::load(&pdf).unwrap().get_pages().len(), 2);
    let copy = root
        .join("book.json.ocr")
        .join(format!("{}.onnx", pack.digests()[0]));
    fs::write(&copy, b"tampered").unwrap();
    assert!(!command(&status).status.success());
    let mut retry = scan;
    *retry.last_mut().unwrap() = "failed.pdf";
    assert!(!command(&retry).status.success());
    assert!(!root.join("failed.pdf").exists());
    assert!(command(&install).status.success());
    assert_eq!(command(&status).stdout, installed.stdout);
}

#[test]
fn the_contact_grid_splits_overviews_without_splitting_the_document() {
    let dir = tempfile::tempdir().unwrap();
    let mut args = [
        "scan",
        "--device",
        "sample",
        "--source",
        "duplex",
        "--pages",
        "2",
        "--folder",
        "sheets",
        "--name",
        "Book",
        "--contact-sheet=0x3",
    ];
    assert!(!run(dir.path(), &args, b"").status.success());
    let sheets = dir.path().join("sheets");
    assert!(!sheets.exists());
    *args.last_mut().unwrap() = "--contact-sheet=1x1";
    success(dir.path(), &args, b"");
    let pdf = lopdf::Document::load(sheets.join("Book.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
    assert!(sheets.join("Book.contact.png").is_file());
    assert!(sheets.join("Book 0002.contact.png").is_file());
    assert_eq!(fs::read_dir(sheets).unwrap().count(), 3);
}

#[test]
fn block_reader_places_rotated_words_in_json_and_searchable_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let mut label = image::RgbImage::from_pixel(120, 40, image::Rgb([255; 3]));
    for (base, rows) in [
        (1, [14, 17, 17, 31, 17, 17, 17]),
        (7, [30, 17, 17, 30, 17, 17, 30]),
        (18, [4, 12, 4, 4, 4, 4, 14]),
        (24, [14, 17, 1, 2, 4, 8, 31]),
    ] {
        for y in 0..21 {
            for x in 0..15 {
                if rows[(y / 3) as usize] & (16 >> (x / 3)) != 0 {
                    label.put_pixel(base * 3 + x, y + 6, image::Rgb([0; 3]));
                }
            }
        }
    }
    image::imageops::rotate90(&label)
        .save(dir.path().join("label.png"))
        .unwrap();
    let output = run(
        dir.path(),
        &["read", "label.png", "--engine", "block", "--json"],
        b"",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["turns"], 3);
    let words = data["lines"][0].as_array().unwrap();
    assert_eq!(words.len(), 2);
    assert_eq!(words[0]["text"], "AB");
    assert_eq!(words[1]["text"], "12");
    let bounds: [f32; 4] = serde_json::from_value(words[0]["bounds"].clone()).unwrap();
    assert_eq!(bounds, [3.0 / 120.0, 6.0 / 40.0, 36.0 / 120.0, 27.0 / 40.0]);
    success(
        dir.path(),
        &[
            "convert",
            "label.png",
            "--ocr",
            "--ocr-engine",
            "block",
            "-o",
            "label.pdf",
        ],
        b"",
    );
    let pdf = lopdf::Document::load(dir.path().join("label.pdf")).unwrap();
    let text = pdf.extract_text(&[1]).unwrap();
    assert!(text.contains("AB") && text.contains("12"), "{text}");
    let invalid = run(
        dir.path(),
        &["read", "label.png", "--engine", "block", "--lang", "fr"],
        b"",
    );
    assert!(!invalid.status.success());
}

#[test]
fn runtime_password_protects_every_feeder_batch_and_split() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("secret"), b"synthetic-value\r\n").unwrap();
    let output = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--batches",
            "2",
            "--folder",
            "out",
            "--name",
            "Part {counter:02}",
            "--max-pages",
            "2",
            "--password-file",
            "secret",
            "--ocr",
        ],
        b"",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for stream in [output.stdout, output.stderr] {
        assert!(!String::from_utf8_lossy(&stream).contains("synthetic-value"));
    }
    assert_eq!(fs::read_dir(root.join("out")).unwrap().count(), 4);
    for counter in 1..=4 {
        let bytes = fs::read(root.join(format!("out/Part {counter:02}.pdf"))).unwrap();
        assert!(lopdf::Document::load_mem(&bytes).unwrap().is_encrypted());
        let pdf = lopdf::Document::load_mem_with_options(
            &bytes,
            lopdf::LoadOptions::with_password("synthetic-value"),
        )
        .unwrap();
        assert_eq!(pdf.get_pages().len(), 2);
        for page in [1, 2] {
            assert!(pdf.extract_text(&[page]).unwrap().contains("42871"));
        }
    }
}

#[test]
fn invalid_or_mixed_password_requests_cannot_create_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for password in [
        vec![b'a'; 4097],
        b"first\nsecond\n".to_vec(),
        b"x\0y".to_vec(),
        vec![255],
        vec![],
    ] {
        fs::write(root.join("private"), &password).unwrap();
        let result = run(
            root,
            &[
                "scan",
                "--device",
                "sample",
                "--password-file",
                "private",
                "-o",
                "failed.pdf",
            ],
            b"",
        );
        assert!(!result.status.success());
        assert!(!root.join("failed.pdf").exists());
    }
    fs::write(root.join("private"), b"valid").unwrap();
    for (arguments, expected) in [
        (&["--also", "tiff"][..], "disable extra copies"),
        (&["--contact-sheet"][..], "disable extra copies"),
        (&["--format", "txt"][..], "requires PDF output"),
        (&["--password-stdin"][..], "cannot be used with"),
        (&["--print-to", "office"][..], "cannot be used with"),
    ] {
        let args = [
            &[
                "scan",
                "--device",
                "sample",
                "--password-file",
                "private",
                "--folder",
                "output",
            ][..],
            arguments,
        ]
        .concat();
        // All of these combinations fail before reading standard input.
        let result = run(root, &args, b"");
        let reason = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success(), "{args:?}");
        assert!(reason.contains(expected), "{args:?} failed with {reason}");
        assert!(!root.join("output").exists());
    }
    fs::write(root.join("key.pdf"), b"keep-this-password").unwrap();
    assert!(
        !run(
            root,
            &[
                "scan",
                "--device",
                "sample",
                "--password-file",
                "key.pdf",
                "-o",
                "key.pdf"
            ],
            b""
        )
        .status
        .success()
    );
    assert_eq!(
        fs::read(root.join("key.pdf")).unwrap(),
        b"keep-this-password"
    );
}

#[test]
fn the_password_line_does_not_consume_manual_series_controls() {
    let dir = tempfile::tempdir().unwrap();
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "5",
            "--password-file",
            "-",
            "-o",
            "book.pdf",
        ],
        b"synthetic\n\nq\n",
    );
    let bytes = fs::read(dir.path().join("book.pdf")).unwrap();
    let doc = lopdf::Document::load_mem_with_options(
        &bytes,
        lopdf::LoadOptions::with_password("synthetic"),
    )
    .unwrap();
    assert_eq!(doc.get_pages().len(), 2);
}

#[test]
fn a_saved_mode_cannot_change_resolution_until_the_caller_overrides_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let scanner = scanna::Scanner::sample();
    let source = scanna::scanner::sources(&scanner).unwrap().remove(0);
    let mut request = source.request(&scanner, source.defaults(), false).unwrap();
    request.resolution = Some(600);
    let mut store = scanna::ProfileStore::default();
    store.profiles.insert(
        "Book".into(),
        scanna::ScanProfile {
            request: Some(request),
            ..Default::default()
        },
    );
    let config = root.join("settings.json");
    store.save(&config).unwrap();
    let original = fs::read(&config).unwrap();
    let previous = root.join("previous.tiff");
    fs::write(&previous, b"keep original").unwrap();
    let args = ["--config", "settings.json", "scan", "--profile", "Book"];
    let result = run(root, &[&args[..], &["-o", "previous.tiff"]].concat(), b"");
    assert!(!result.status.success());
    let message = String::from_utf8_lossy(&result.stderr);
    assert!(
        message.contains("Saved source settings unavailable"),
        "{message}"
    );
    assert_eq!(fs::read(previous).unwrap(), b"keep original");
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    success(
        root,
        &[&args[..], &["--dpi", "300", "-o", "new.tiff"]].concat(),
        b"",
    );
    let batch = scanna::ImportBatch::from_paths(vec![root.join("new.tiff")]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages.len(), 1);
    assert_eq!(batch.pages[0].dpi(), Some([300.; 2]));
    assert_eq!(fs::read(config).unwrap(), original);
}
