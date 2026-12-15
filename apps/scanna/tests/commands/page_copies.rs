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
fn copies_are_readable_while_the_feeder_is_still_waiting() {
    use std::{sync::mpsc, thread, time::Duration};

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (endpoint, server, release) = super::service::paused();
    let mut child = support::client()
        .current_dir(root)
        .args([
            "scan",
            "--device",
            &endpoint,
            "--source",
            "duplex",
            "--color",
            "gray",
            "--dpi",
            "600",
            "--page-folder",
            ".",
            "--page-format",
            "tiff",
            "--book-spread",
            "--side-details",
            "-o",
            "sheets.tiff",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let messages = BufReader::new(child.stderr.take().unwrap());
    let (send, lines) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in messages.lines() {
            if send.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let mut sides = 0;
    let mut copies = 0;
    for _ in 0..12 {
        let line = lines.recv_timeout(Duration::from_secs(15)).unwrap();
        if let Some(path) = line.strip_prefix("Page copy saved at ") {
            copies += 1;
            let file = root.join(path);
            assert!(
                file.ends_with(format!("Scan 0001/Page {copies:04}.tiff")),
                "{line}"
            );
            assert_eq!(image::image_dimensions(file).unwrap(), (660, 820));
        } else {
            sides += 1;
            let face = if sides % 2 == 1 { "front" } else { "back" };
            assert_eq!(
                line,
                format!("Received side {sides} (1320 x 820 px, {face}, 8 bits per channel).")
            );
        }
    }
    assert_eq!((sides, copies), (4, 8));
    assert!(child.try_wait().unwrap().is_none());
    let output = root.join("sheets.tiff");
    assert!(!output.exists());
    release.send(()).unwrap();
    let result = child.wait_with_output().unwrap();
    reader.join().unwrap();
    server.join().unwrap();
    assert!(result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(lines.into_iter().collect::<Vec<_>>(), Vec::<String>::new());
    let batch = scanna::ImportBatch::from_paths(vec![output]);
    assert!(batch.failures.is_empty());
    assert_eq!(batch.pages.len(), 8);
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
        vec!["--keep-page-groups"],
        vec!["--keep-page-groups", "--page-folder", "."],
        vec![
            "--keep-page-groups",
            "--page-folder",
            ".",
            "--page-format",
            "jpeg",
        ],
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
fn page_copies_use_the_group_at_capture_even_if_the_final_tiff_omits_names() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("incoming.tif");
    let mut page =
        scanna::Page::from_image(image::DynamicImage::new_luma8(32, 16), "Source".into()).unwrap();
    page.set_group("Original");
    page.include_group_in_tiff(true);
    scanna::ExportFormat::Tiff
        .write_new(&[page], &path)
        .unwrap();
    let device = scanna::Scanner::from_file(&path).unwrap();
    let scan = [
        "scan",
        "--device",
        &device.id,
        "--page-folder",
        ".",
        "--page-format",
        "tiff",
    ];
    let result = run(
        root,
        &[
            &scan[..],
            &["--keep-page-groups", "--series", "0", "-o", "final.tiff"],
        ]
        .concat(),
        "group Café, Lyon\n\nungroup\n\nsource\n\nq\n".as_bytes(),
    );
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(
        result.status.success() && !log.contains("Unknown series command"),
        "{log}"
    );
    let copies = scanna::ImportBatch::from_paths(
        (1..=4)
            .map(|index| root.join(format!("Scan 0001/Page {index:04}.tiff")))
            .collect(),
    );
    assert!(copies.failures.is_empty());
    assert!(copies.pages.iter().map(scanna::Page::group).eq([
        Some("Original"),
        Some("Café, Lyon"),
        None,
        Some("Original")
    ]));
    let finished = scanna::ImportBatch::from_paths(vec![root.join("final.tiff")]);
    assert!(finished.failures.is_empty());
    assert_eq!(finished.pages.len(), 4);
    assert!(finished.pages.iter().all(|page| page.group().is_none()));

    let result = support::client()
        .current_dir(root)
        .env("SCANNA_KEEP_PAGE_GROUPS", "true")
        .args(scan)
        .args([
            "--keep-page-groups=false",
            "--keep-tiff-groups",
            "-o",
            "named.tiff",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let read = scanna::ImportBatch::from_paths(vec![
        root.join("Scan 0002/Page 0001.tiff"),
        root.join("named.tiff"),
    ]);
    assert!(read.failures.is_empty());
    assert!(
        read.pages
            .iter()
            .map(scanna::Page::group)
            .eq([None, Some("Original")])
    );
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
