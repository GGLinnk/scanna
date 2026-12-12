//! Use a specified service without contacting a native driver or multicast discovery.

use super::{fs, run, service, success};

#[test]
fn the_console_can_inspect_and_select_the_compatible_network_mode() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (endpoint, server) = service::start(true);
    let response = run(root, &["devices", "--airscan", &endpoint], b"");
    server.join().unwrap();
    assert!(response.status.success());
    let modes = String::from_utf8(response.stdout).unwrap();
    assert!(modes.contains("duplex\tDuplex · RGB · 300 DPI"), "{modes}");
    assert!(
        modes.contains("duplex-2\tDuplex · Gray · 600 DPI"),
        "{modes}"
    );
    let (endpoint, server) = service::start(false);
    success(
        root,
        &[
            "scan",
            "--device",
            &endpoint,
            "--source",
            "duplex",
            "--color",
            "gray",
            "--dpi",
            "600",
            "--rotate-backs",
            "-o",
            "sheets.tiff",
        ],
        b"",
    );
    server.join().unwrap();
    let batch = scanna::ImportBatch::from_paths(vec![root.join("sheets.tiff")]);
    assert!(batch.failures.is_empty());
    service::check(&batch.pages);
}

#[test]
fn invalid_network_settings_preserve_the_output_and_never_request_a_scan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("previous.pdf"), b"original").unwrap();
    let (endpoint, server) = service::start(true);
    let response = run(
        root,
        &[
            "scan",
            "--device",
            &endpoint,
            "--source",
            "duplex",
            "--color",
            "rgb",
            "--dpi",
            "600",
            "-o",
            "previous.pdf",
        ],
        b"",
    );
    server.join().unwrap();
    assert!(!response.status.success());
    assert!(String::from_utf8_lossy(&response.stderr).contains("resolution and color"));
    assert_eq!(fs::read(root.join("previous.pdf")).unwrap(), b"original");
}
