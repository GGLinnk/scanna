//! Change a group between physical captures without precomputing the page count.

use super::{fs, run, success, support};

#[test]
fn a_stopped_series_reuses_groups_and_keeps_every_protected_spread() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let config = br#"{"profiles":{"Book":{"group":"Orders","batch":{"per_group":true}}}}"#;
    fs::write(root.join("settings.json"), config).unwrap();
    let result = run(
        root,
        &[
            "--config",
            "settings.json",
            "scan",
            "--device",
            "sample",
            "--profile",
            "Book",
            "--series",
            "0",
            "--book-spread",
            "--folder",
            "out",
            "--name",
            "{group}",
            "--password-stdin",
        ],
        "secret\ngroup  Café, June  \n\ngroup Orders\n\nungroup\n\nq\n".as_bytes(),
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(root.join("settings.json")).unwrap(), config);
    let output = root.join("out");
    assert_eq!(fs::read_dir(&output).unwrap().count(), 3);
    for (name, count) in [("Orders", 4), ("Café, June", 2), ("Scanna", 2)] {
        let bytes = fs::read(output.join(format!("{name}.pdf"))).unwrap();
        let mut locked = lopdf::Document::load_mem(&bytes).unwrap();
        assert!(locked.is_encrypted() && locked.decrypt("wrong").is_err());
        let pdf = lopdf::Document::load_mem_with_options(
            &bytes,
            lopdf::LoadOptions::with_password("secret"),
        )
        .unwrap();
        assert_eq!(pdf.get_pages().len(), count);
        for id in pdf.get_pages().values() {
            let image = &pdf.get_page_images(*id).unwrap()[0];
            assert_eq!((image.width, image.height), (660, 820));
        }
    }
}

#[test]
fn finishing_while_the_feeder_is_open_saves_the_last_group_without_polling_again() {
    use std::{
        io::{BufRead, BufReader, Write},
        process::Stdio,
    };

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
            "--batches",
            "3",
            "--interval",
            "1",
            "--rotate-backs",
            "--side-details",
            "--group",
            "Orders",
            "--keep-tiff-groups",
            "--folder",
            "reports",
            "--format",
            "tiff",
            "--name",
            "{group}",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut progress = BufReader::new(child.stderr.take().unwrap());
    let mut log = String::new();
    while !log.contains("Received side 4 ") {
        assert!(progress.read_line(&mut log).unwrap() > 0, "{log}");
    }
    child.stdin.take().unwrap().write_all(b"q\n").unwrap();
    assert!(child.try_wait().unwrap().is_none());
    let output = root.join("reports/Orders.tiff");
    assert!(!output.exists());
    release.send(()).unwrap();
    child.stderr = Some(progress.into_inner());
    let result = child.wait_with_output().unwrap();
    server.join().unwrap();
    log.push_str(&String::from_utf8_lossy(&result.stderr));
    assert!(result.status.success(), "{log}");
    assert_eq!(log.matches("Received side ").count(), 4);
    assert_eq!(fs::read_dir(root.join("reports")).unwrap().count(), 1);
    let batch = scanna::ImportBatch::from_paths(vec![output]);
    assert!(batch.failures.is_empty());
    super::service::check(&batch.pages, 8);
    assert!(
        batch
            .pages
            .iter()
            .all(|page| page.group() == Some("Orders"))
    );
}

#[test]
fn changing_the_next_batch_preserves_duplex_pairs_and_the_pause() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(
        dir.path(),
        &[
            "scan",
            "--device",
            "sample",
            "--source",
            "duplex",
            "--pages",
            "2",
            "--batches",
            "3",
            "--interval",
            "60",
            "--group",
            "North",
            "--split-by-group",
            "--folder",
            "out",
            "--name",
            "{group}",
        ],
        b"p\ngroup South\n\ngroup West\n\n",
    );
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{log}");
    assert_eq!(log.matches("Paused.").count(), 3);
    assert!(!log.contains("Timer running"));
    let files = dir.path().join("out");
    assert_eq!(fs::read_dir(&files).unwrap().count(), 3);
    for name in ["North", "South", "West"] {
        let document = lopdf::Document::load(files.join(format!("{name}.pdf"))).unwrap();
        assert_eq!(document.get_pages().len(), 2);
    }
}

#[test]
fn group_edits_never_advance_the_timer_or_override_a_per_page_list() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let result = run(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "4",
            "--interval",
            "1",
            "--group",
            "First",
            "--split-by-group",
            "--folder",
            "out",
            "--name",
            "{group}",
        ],
        b"group  \ngroup Second\n",
    );
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{log}");
    assert!(log.contains("Unknown series command") && log.contains("Paused."));
    assert_eq!(fs::read_dir(root.join("out")).unwrap().count(), 1);
    assert!(root.join("out/First.pdf").is_file());
    success(
        root,
        &[
            "scan", "--device", "sample", "--series", "2", "--groups", "One,Two", "--folder",
            "list", "--name", "{group}",
        ],
        b"group Third\n\n",
    );
    assert!(root.join("list/One.pdf").is_file());
    assert!(root.join("list/Two.pdf").is_file());
    assert!(!root.join("list/Third.pdf").exists());
}

#[test]
fn a_single_file_destination_rejects_split_output_before_acquisition() {
    let dir = tempfile::tempdir().unwrap();
    let result = support::client()
        .current_dir(dir.path())
        .env("SCANNA_SPLIT_BY_GROUP", "true")
        .args([
            "scan",
            "--device",
            "sample",
            "--progress",
            "-o",
            "single.pdf",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("Received side"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
