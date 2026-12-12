use super::run;
use std::fs;

#[test]
fn language_discovery_reports_the_running_process_without_creating_settings() {
    let dir = tempfile::tempdir().unwrap();
    let result = run(dir.path(), &["ocr-languages"], b"");
    assert!(result.status.success(), "{:?}", result.stderr);
    let status: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    #[cfg(target_os = "linux")]
    assert_eq!(status["status"], "unsupported");
    #[cfg(windows)]
    assert_eq!(status["status"], "package_required");
    assert_eq!(
        status,
        serde_json::to_value(scanna::SystemOcr::discover().unwrap()).unwrap()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn an_unsigned_package_needs_a_publisher_and_never_replaces_existing_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("archive.msix");
    let args = ["package", "-o", "archive.msix"];
    let result = run(dir.path(), &args, b"");
    assert!(!result.status.success());
    assert!(!path.exists());
    fs::write(&path, "original").unwrap();
    let result = run(
        dir.path(),
        &["package", "-o", "archive.msix", "--publisher", "CN=Example"],
        b"",
    );
    assert!(!result.status.success());
    assert_eq!(fs::read(&path).unwrap(), b"original");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(windows)]
#[test]
fn a_portable_reader_explains_the_missing_identity_and_leaves_no_pdf() {
    let dir = tempfile::tempdir().unwrap();
    image::GrayImage::new(200, 200)
        .save(dir.path().join("page.png"))
        .unwrap();
    let result = run(
        dir.path(),
        &[
            "convert",
            "page.png",
            "--ocr",
            "--ocr-engine",
            "system",
            "-o",
            "scan.pdf",
        ],
        b"",
    );
    assert!(!result.status.success());
    let explanation = String::from_utf8_lossy(&result.stderr);
    assert!(explanation.contains("packaged Scanna"), "{explanation}");
    assert!(!dir.path().join("scan.pdf").exists());
}
