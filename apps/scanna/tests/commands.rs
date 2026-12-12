//! Launches the compiled binary in an isolated output directory without a desktop or device.

use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(dir: &Path, arguments: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_scanna"))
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
