//! Use a specified service without contacting a native driver or multicast discovery.

use super::{fs, run, service, success};

#[test]
fn the_console_can_inspect_and_select_the_compatible_network_mode() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (endpoint, server) = service::start(None, false);
    let response = run(root, &["devices", "--airscan", &endpoint], b"");
    server.join().unwrap();
    assert!(response.status.success());
    let modes = String::from_utf8(response.stdout).unwrap();
    assert!(modes.contains("duplex\tDuplex · RGB · 300 DPI"), "{modes}");
    assert!(
        modes.contains("duplex-2\tDuplex · Gray · 600 DPI"),
        "{modes}"
    );
    assert!(
        modes.contains("duplex-3\tDuplex · Gray 16 · 450 DPI\t450 DPI\tGrayscale (16-bit)"),
        "{modes}"
    );
    let (endpoint, server) = service::start(Some(8), false);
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
    service::check(&batch.pages, 8);
}

#[test]
fn the_console_preserves_all_sixteen_bits_of_each_rotated_feeder_page() {
    let dir = tempfile::tempdir().unwrap();
    let (endpoint, server) = service::start(Some(16), false);
    success(
        dir.path(),
        &[
            "scan",
            "--device",
            &endpoint,
            "--source",
            "duplex",
            "--color",
            "gray16",
            "--dpi",
            "450",
            "--rotate-backs",
            "-o",
            "gray.tiff",
        ],
        b"",
    );
    server.join().unwrap();
    let batch = scanna::ImportBatch::from_paths(vec![dir.path().join("gray.tiff")]);
    assert!(batch.failures.is_empty());
    service::check(&batch.pages, 16);
}

#[test]
fn invalid_network_settings_preserve_the_output_and_never_request_a_scan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("previous.pdf"), b"original").unwrap();
    let (endpoint, server) = service::start(None, false);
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

#[test]
fn transfer_limits_require_positive_integers_and_flags_override_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("previous.pdf"), b"original").unwrap();
    for (flag, variable) in [
        ("--airscan-header-seconds", "SCANNA_AIRSCAN_HEADER_SECONDS"),
        ("--airscan-page-seconds", "SCANNA_AIRSCAN_PAGE_SECONDS"),
        ("--scan-sides", "SCANNA_SCAN_SIDES"),
        ("--scan-mib", "SCANNA_SCAN_MIB"),
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        ("--sane-page-mib", "SCANNA_SANE_PAGE_MIB"),
    ] {
        for value in ["0", "1.5", "4294967296"] {
            let response = run(root, &["scan", flag, value, "-o", "previous.pdf"], b"");
            assert_eq!(response.status.code(), Some(2));
            assert!(String::from_utf8_lossy(&response.stderr).contains(flag));
        }
        let invalid = super::support::client()
            .current_dir(root)
            .env(variable, "0")
            .args(["devices", "--airscan", "invalid"])
            .output()
            .unwrap();
        assert_eq!(invalid.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&invalid.stderr).contains(flag));
        for before in [true, false] {
            let (endpoint, server) = service::start(None, false);
            let mut command = super::support::client();
            command.current_dir(root).env(variable, "0");
            if before {
                command.args([flag, "601"]);
            }
            command.args(["devices", "--airscan", &endpoint]);
            if !before {
                command.args([flag, "601"]);
            }
            let valid = command.output().unwrap();
            assert!(
                valid.status.success(),
                "{}",
                String::from_utf8_lossy(&valid.stderr)
            );
            server.join().unwrap();
        }
    }
    assert_eq!(fs::read(root.join("previous.pdf")).unwrap(), b"original");
}
