//! Per-area files survive a stopped series independently of the final document.

use super::{Stdio, Write, fs, run, support};
use std::io::{self, BufRead, BufReader, Read};

#[test]
fn the_next_manual_page_waits_with_both_crops_already_saved() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut child = support::client()
        .current_dir(root)
        .args([
            "scan",
            "--device",
            "sample",
            "--series",
            "0",
            "--interval",
            "0",
            "--page-folder",
            ".",
            "--book-spread",
            "--rotate",
            "90",
            "-o",
            "series.pdf",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut progress = BufReader::new(child.stderr.take().unwrap());
    let mut input = child.stdin.take().unwrap();
    for number in 1..=4 {
        let mut line = String::new();
        progress.read_line(&mut line).unwrap();
        let name = format!("Page {number:04}.png");
        assert!(
            line.starts_with("Page copy saved at ") && line.trim_end().ends_with(&name),
            "{line}"
        );
        assert!(!root.join("series.pdf").exists());
        assert_eq!(
            image::image_dimensions(root.join("Scan 0001").join(name)).unwrap(),
            (820, 660)
        );
        if number % 2 == 0 {
            let mut prompt = String::new();
            progress.read_line(&mut prompt).unwrap();
            assert!(prompt.contains("Replace the page"), "{prompt}");
            input
                .write_all(if number == 2 { b"\n" } else { b"q\n" })
                .unwrap();
        }
    }
    drop(input);
    child.stderr = Some(progress.into_inner());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    assert_eq!(
        lopdf::Document::load(root.join("series.pdf"))
            .unwrap()
            .get_pages()
            .len(),
        4
    );
}

#[test]
fn a_new_feeder_run_uses_a_fresh_folder_and_keeps_each_batch_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let previous = root.join("Scan 0001");
    fs::create_dir(&previous).unwrap();
    let original = previous.join("Page 0001.tiff");
    fs::write(&original, b"existing").unwrap();
    let output = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--batches",
            "2",
            "--page-folder",
            ".",
            "--page-format",
            "tiff",
            "--folder",
            "reports",
            "--name",
            "Batch {counter:02}",
        ],
        b"\n",
    );
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    assert_eq!(log.matches("Page copy saved at").count(), 4);
    let paths = (1..=4)
        .map(|i| root.join(format!("Scan 0002/Page {i:04}.tiff")))
        .collect();
    let input = scanna::ImportBatch::from_paths(paths);
    assert!(input.failures.is_empty());
    use scanna::SheetSide::{Back, Front};
    assert!(
        input
            .pages
            .iter()
            .filter_map(scanna::Page::sheet_side)
            .eq([Front, Back, Front, Back])
    );
    assert_eq!(fs::read(original).unwrap(), b"existing");
    for i in 1..=2 {
        let pdf = root.join(format!("reports/Batch {i:02}.pdf"));
        assert_eq!(lopdf::Document::load(pdf).unwrap().get_pages().len(), 2);
    }
}

#[test]
fn a_protected_scan_or_invalid_copy_request_never_starts_the_device() {
    let dir = tempfile::tempdir().unwrap();
    for flags in [
        vec!["--password-stdin", "--page-folder", "."],
        vec!["--password-file", "secret", "--page-folder", "."],
        vec!["--page-format", "jpeg"],
        vec!["--page-folder", ".", "--page-format", "pdf"],
        vec!["--page-folder", ".", "--page-format", "file.png"],
        vec!["--page-folder", "missing"],
    ] {
        let args = [
            &["scan", "--device", "sample", "--progress", "-o", "book.pdf"][..],
            &flags,
        ]
        .concat();
        // A rejected command can exit before the parent gets a chance to write.
        let (mut input, mut send) = io::pipe().unwrap();
        let password = b"private-test-password\n";
        send.write_all(password).unwrap();
        drop(send);
        let output = support::client()
            .current_dir(dir.path())
            .args(&args)
            .stdin(input.try_clone().unwrap())
            .output()
            .unwrap();
        let mut unread = Vec::new();
        input.read_to_end(&mut unread).unwrap();
        assert_eq!(unread, password, "Read password for {args:?}");
        let log = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{args:?}");
        assert!(
            !log.contains("Received side") && !log.contains("private-test-password"),
            "{log}"
        );
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}

#[test]
fn losing_the_copy_folder_stops_the_series_and_recovers_the_document() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("series.pdf"), b"original").unwrap();
    let mut child = support::client()
        .current_dir(root)
        .args([
            "scan",
            "--device",
            "sample",
            "--series",
            "2",
            "--interval",
            "0",
            "--page-folder",
            ".",
            "-o",
            "series.pdf",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut progress = BufReader::new(child.stderr.take().unwrap());
    let mut log = String::new();
    while !log.contains("Replace the page") {
        assert!(progress.read_line(&mut log).unwrap() > 0, "{log}");
    }
    fs::rename(root.join("Scan 0001"), root.join("retained")).unwrap();
    child.stdin.take().unwrap().write_all(b"\n").unwrap();
    child.stderr = Some(progress.into_inner());
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    log.push_str(&String::from_utf8_lossy(&output.stderr));
    assert!(
        log.contains("Page copies stopped") && log.contains("Recovered 2 pages"),
        "{log}"
    );
    assert!(!root.join("Scan 0001").exists());
    assert_eq!(
        image::image_dimensions(root.join("retained/Page 0001.png")).unwrap(),
        (1320, 820)
    );
    assert_eq!(fs::read(root.join("series.pdf")).unwrap(), b"original");
    assert_eq!(
        lopdf::Document::load(root.join("series.recovered-1.pdf"))
            .unwrap()
            .get_pages()
            .len(),
        2
    );
}
