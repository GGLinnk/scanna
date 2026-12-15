//! Observe physical captures independently of the output pages and any attached terminal.

use super::{Output, Stdio, Write, run, support};
use std::path::Path;

fn reports(result: &Output, count: usize) {
    let output = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{output}");
    let sides: Vec<_> = output
        .lines()
        .filter(|line| line.starts_with("Received side "))
        .collect();
    let expected: Vec<_> = (1..=count)
        .map(|number| format!("Received side {number} (1320 x 820 px)."))
        .collect();
    assert_eq!(sides, expected, "{output}");
}

fn pages(file: &Path) -> usize {
    lopdf::Document::load(file).unwrap().get_pages().len()
}

#[test]
fn two_sides_make_four_views_without_changing_standard_output() {
    let root = tempfile::tempdir().unwrap();
    let args = [
        "scan",
        "--device",
        "sample",
        "--source",
        "duplex",
        "--pages",
        "2",
        "--book-spread",
        "-o",
        "pair.pdf",
    ];
    let silent = run(root.path(), &args, b"");
    reports(&silent, 0);
    let args = [&args[..], &["--progress"]].concat();
    let progress = run(root.path(), &args, b"");
    reports(&progress, 2);
    assert_eq!(progress.stdout, silent.stdout);
    assert_eq!(pages(&root.path().join("pair.pdf")), 4);
}

#[test]
fn a_manual_series_counts_both_captures_before_quitting() {
    let root = tempfile::tempdir().unwrap();
    let result = run(
        root.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "0",
            "--interval",
            "0",
            "--progress",
            "-o",
            "series.pdf",
        ],
        b"\nq\n",
    );
    reports(&result, 2);
    assert_eq!(pages(&root.path().join("series.pdf")), 2);
}

#[test]
fn progress_from_the_environment_keeps_counting_across_batches() {
    let root = tempfile::tempdir().unwrap();
    let mut child = support::client()
        .current_dir(root.path())
        .env("SCANNA_PROGRESS", "true")
        .args([
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--batches",
            "2",
            "--interval",
            "0",
            "--folder",
            "out",
            "--name",
            "Batch {counter:02}",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"\n").unwrap();
    reports(&child.wait_with_output().unwrap(), 4);
    for file in ["out/Batch 01.pdf", "out/Batch 02.pdf"] {
        assert_eq!(pages(&root.path().join(file)), 2);
    }
}

fn manual_series(root: &Path, options: &[&str]) -> std::process::Child {
    support::client()
        .current_dir(root)
        .args([
            "scan",
            "--device",
            "sample",
            "--series",
            "2",
            "--interval",
            "0",
            "--progress",
            "-o",
            "both.pdf",
        ])
        .args(options)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn an_edit_between_scans_keeps_the_external_copy_and_both_completed_pages() {
    use std::{
        fs,
        io::{BufRead, BufReader},
    };

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("both.pdf");
    fs::write(&path, b"before").unwrap();
    let mut child = manual_series(folder.path(), &[]);
    let mut progress = BufReader::new(child.stderr.take().unwrap());
    let mut first = String::new();
    progress.read_line(&mut first).unwrap();
    // The prompt and the progress reporter run on different threads.
    assert!(
        first.starts_with("Received side 1") || first.starts_with("Replace the page"),
        "{first}"
    );
    fs::write(&path, b"edited").unwrap();
    let mut diagnostics = first.into_bytes();
    diagnostics.extend_from_slice(progress.buffer());
    child.stderr = Some(progress.into_inner());
    child.stdin.take().unwrap().write_all(b"\n").unwrap();
    let result = child.wait_with_output().unwrap();
    diagnostics.extend_from_slice(&result.stderr);
    let message = String::from_utf8_lossy(&diagnostics);
    assert!(!result.status.success());
    let (before, after) = message.split_once("Received side 2").unwrap();
    assert!(before.contains("Received side 1"), "{message}");
    assert!(before.contains("Replace the page"), "{message}");
    assert!(after.contains("destination changed"), "{message}");
    assert!(message.contains("both.recovered-1.pdf"), "{message}");
    assert_eq!(fs::read(path).unwrap(), b"edited");
    assert_eq!(pages(&folder.path().join("both.recovered-1.pdf")), 2);
}

fn without_diagnostics(root: &Path, input: &[u8]) {
    let mut child = manual_series(root, &["--page-folder", "."]);
    drop(child.stderr.take());
    child.stdin.take().unwrap().write_all(input).unwrap();
    assert!(child.wait().unwrap().success());
    assert!(root.join("Scan 0001/Page 0001.png").is_file());
}

#[test]
fn a_closed_diagnostic_pipe_cannot_discard_a_series() {
    let root = tempfile::tempdir().unwrap();
    without_diagnostics(root.path(), b"\n");
    assert!(root.path().join("Scan 0001/Page 0002.png").is_file());
    assert_eq!(pages(&root.path().join("both.pdf")), 2);
}

#[test]
fn a_closed_diagnostic_pipe_preserves_the_original_and_the_partial_document() {
    let root = tempfile::tempdir().unwrap();
    let original = root.path().join("both.pdf");
    std::fs::write(&original, b"existing").unwrap();
    without_diagnostics(root.path(), b"q\n");
    assert_eq!(std::fs::read(original).unwrap(), b"existing");
    assert_eq!(pages(&root.path().join("both.recovered-1.pdf")), 1);
}

#[test]
fn progress_omits_file_names_and_reports_the_size_before_software_crops() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("personal.png");
    image::GrayImage::new(72, 43).save(&source).unwrap();
    let device = format!("file:{}", source.display());
    let result = run(
        root.path(),
        &[
            "scan",
            "--device",
            &device,
            "--progress",
            "--book-spread",
            "-o",
            "pair.pdf",
        ],
        b"",
    );
    let report = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{report}");
    assert_eq!(report.trim(), "Received side 1 (72 x 43 px).");
    assert_eq!(pages(&root.path().join("pair.pdf")), 2);
}
