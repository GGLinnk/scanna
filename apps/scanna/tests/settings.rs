//! Exercise client option precedence without changing the environment of the test runner.

use std::{path::Path, process::Command};

fn scanner(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scanna"));
    command
        .current_dir(root)
        .env("SCANNA_CONFIG", "private-settings.json")
        .env("SCANNA_DEVICE", "sample")
        .env("SCANNA_SOURCE", "duplex")
        .env("SCANNA_OUTPUT", "inherited.pdf")
        .env("SCANNA_PAGES", "2")
        .env("SCANNA_OCR", "true");
    command
}

#[test]
fn client_options_override_environment_values_and_help_hides_them() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let help = scanner(dir).args(["scan", "--help"]).output().unwrap();
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    for key in [
        "SCANNA_CONFIG",
        "SCANNA_PAGES",
        "SCANNA_OCR",
        "SCANNA_AIRSCAN_TRUST",
    ] {
        assert!(help.contains(key), "{key} absent");
    }
    assert!(!help.contains("private-settings.json"));
    assert!(!help.contains("inherited.pdf"));
    let invalid = scanner(dir)
        .args(["scan", "--pages", "1"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(!dir.join("inherited.pdf").exists());
    let result = scanner(dir)
        .args(["scan", "-o", "explicit.pdf"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!dir.join("inherited.pdf").exists());
    let pdf = lopdf::Document::load(dir.join("explicit.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
    for page in [1, 2] {
        assert!(pdf.extract_text(&[page]).unwrap().contains("42871"));
    }
}

#[test]
fn invalid_authority_selection_leaves_the_destination_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let result = scanner(temp.path())
        .args(["scan", "--airscan-trust", "relative.json"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(!temp.path().join("inherited.pdf").exists());
}

#[test]
fn the_host_gets_one_json_error_even_when_scanner_setup_fails() {
    let dir = tempfile::tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .current_dir(dir.path())
        .env("SCANNA_AIRSCAN_TRUST", "missing.json")
        .args([
            "plugin",
            "--no-probe",
            "--device",
            "sample",
            "-o",
            "untouched.pdf",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["protocol"], 1);
    assert_eq!(report["ok"], false);
    assert!(
        report["error"]
            .as_str()
            .unwrap()
            .contains("SCANNA_AIRSCAN_TRUST")
    );
    assert!(!dir.path().join("untouched.pdf").exists());
}
