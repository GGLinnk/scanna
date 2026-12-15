//! Resource limits act on physical sides before progress, groups, copies and cleanup.

use super::{fs, run, support};
use scanna::{ImportBatch, SheetSide};

#[test]
fn the_console_counts_streamed_source_bytes_and_recovers_only_the_accepted_front() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for name in ["book.tiff", "book.recovered-1.tiff"] {
        fs::write(root.join(name), b"previous").unwrap();
    }
    let output = support::client()
        .current_dir(root)
        .env("SCANNA_SCAN_MIB", "4")
        .args([
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--group",
            "Order",
            "--keep-tiff-groups",
            "--progress",
            "--page-folder",
            ".",
            "--page-format",
            "tiff",
            "--keep-page-groups",
            "-o",
            "book.tiff",
        ])
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{log}");
    assert!(
        log.contains("Scan exceeds 4 MiB") && log.contains("Recovered"),
        "{log}"
    );
    assert_eq!(log.matches("Received side ").count(), 1);
    assert_eq!(log.matches("Page copy saved at").count(), 1);
    for name in ["book.tiff", "book.recovered-1.tiff"] {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"previous");
    }
    let copies = root.join("Scan 0001");
    assert_eq!(fs::read_dir(&copies).unwrap().count(), 1);
    for path in [
        root.join("book.recovered-2.tiff"),
        copies.join("Page 0001.tiff"),
    ] {
        let stack = ImportBatch::from_paths(vec![path]);
        assert!(stack.failures.is_empty());
        assert_eq!(stack.pages.len(), 1);
        assert_eq!(stack.pages[0].sheet_side(), Some(SheetSide::Front));
        assert_eq!(stack.pages[0].group(), Some("Order"));
    }
}

#[test]
fn the_side_limit_distinguishes_incomplete_duplex_from_a_requested_stop() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let common = [
        "scan",
        "--device",
        "sample",
        "--source",
        "duplex-mixed",
        "--skip-blank-backs",
        "--scan-sides",
        "2",
        "--progress",
    ];
    let partial = run(root, &[&common[..], &["-o", "partial.tiff"]].concat(), b"");
    let log = String::from_utf8_lossy(&partial.stderr);
    assert_eq!(partial.status.code(), Some(1), "{log}");
    assert!(log.contains("Scan side limit reached (2)"), "{log}");
    assert_eq!(log.matches("Received side ").count(), 2);
    let kept = ImportBatch::from_paths(vec![root.join("partial.tiff")]);
    assert!(kept.failures.is_empty());
    assert_eq!(kept.pages.len(), 2);
    assert_eq!(kept.pages[1].sheet_side(), Some(SheetSide::Back));
    assert!(kept.pages[1].source_is_blank());

    let complete = run(
        root,
        &[&common[..], &["--pages", "2", "-o", "complete.tiff"]].concat(),
        b"",
    );
    assert!(
        complete.status.success(),
        "{}",
        String::from_utf8_lossy(&complete.stderr)
    );
    let cleaned = ImportBatch::from_paths(vec![root.join("complete.tiff")]);
    assert_eq!(cleaned.pages.len(), 1);
    assert_eq!(cleaned.pages[0].sheet_side(), Some(SheetSide::Front));
}

#[test]
fn the_next_manual_capture_starts_fresh_and_each_spread_counts_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let output = run(
        root,
        &[
            "--scan-sides",
            "1",
            "--scan-mib",
            "4",
            "scan",
            "--device",
            "sample",
            "--series",
            "0",
            "--interval",
            "0",
            "--book-spread",
            "-o",
            "book.pdf",
        ],
        b"\nq\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        lopdf::Document::load(root.join("book.pdf"))
            .unwrap()
            .get_pages()
            .len(),
        4
    );
}

#[test]
fn page_limits_accept_exact_values_and_never_replace_a_file_on_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let destination = root.join("original.tiff");
    fs::write(&destination, b"preserve").unwrap();
    for (flag, variable, issue) in [
        (
            "--page-bytes",
            "SCANNA_PAGE_BYTES",
            "Page input exceeds 10 bytes",
        ),
        (
            "--page-pixels",
            "SCANNA_PAGE_PIXELS",
            "Page exceeds 10 pixels",
        ),
    ] {
        for value in ["0", "0.5", "18446744073709551616"] {
            let response = run(
                root,
                &[
                    "scan",
                    "--device",
                    "sample",
                    flag,
                    value,
                    "-o",
                    "original.tiff",
                ],
                b"",
            );
            assert_eq!(response.status.code(), Some(2));
            assert!(String::from_utf8_lossy(&response.stderr).contains(flag));
        }
        let rejected = support::client()
            .current_dir(root)
            .env(variable, "10")
            .args([
                "scan",
                "--device",
                "sample",
                "--progress",
                "-o",
                "original.tiff",
            ])
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&rejected.stderr);
        assert_eq!(rejected.status.code(), Some(1), "{log}");
        assert!(
            log.contains(issue) && !log.contains("Received side"),
            "{log}"
        );
        assert_eq!(fs::read(&destination).unwrap(), b"preserve");
    }
    let valid = support::client()
        .current_dir(root)
        .env("SCANNA_PAGE_BYTES", "0")
        .env("SCANNA_PAGE_PIXELS", "0")
        .args([
            "--page-bytes",
            "4294967296",
            "scan",
            "--device",
            "sample",
            "--page-pixels",
            "18446744073709551615",
            "-o",
            "valid.tiff",
        ])
        .output()
        .unwrap();
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );
    assert_eq!(
        ImportBatch::from_paths(vec![root.join("valid.tiff")])
            .pages
            .len(),
        1
    );
}
