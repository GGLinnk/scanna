//! Check the system SANE interface using only its test backend.

#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

fn capture(root: &Path, args: &[&str]) {
    let output = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .current_dir(root)
        .env("SANE_CONFIG_DIR", root)
        .args(["--config", "isolated.json", "scan", "--device", "test:0"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Test acquisition failed for {args:?} with {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "Requires libsane and the SANE test backend"]
fn flatbed_and_feeder_use_real_sane_calls_without_a_physical_scanner() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("dll.conf"), b"test\n").unwrap();
    capture(
        root,
        &[
            "--series",
            "2",
            "--interval",
            "1",
            "--color",
            "rgb",
            "--folder",
            "sheets",
            "--format",
            "png",
        ],
    );
    let sheets = fs::read_dir(root.join("sheets"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(sheets.len(), 2);
    for sheet in sheets {
        let image = image::open(sheet.path()).unwrap();
        assert_eq!(image.color(), image::ColorType::Rgb8);
        assert!(image.width() > 0 && image.height() > 0);
    }
    capture(
        root,
        &["--scan-area", "5,7,50,25", "--dpi", "300", "-o", "area.png"],
    );
    let (width, height) = image::image_dimensions(root.join("area.png")).unwrap();
    assert!(width.abs_diff(591) <= 1 && height.abs_diff(295) <= 1);
    for (limit, expected) in [("3", 3), ("0", 10)] {
        let filename = format!("feeder-{limit}.pdf");
        capture(
            root,
            &[
                "--source",
                "Automatic Document Feeder",
                "--dpi",
                "150",
                "--pages",
                limit,
                "-o",
                &filename,
            ],
        );
        let pdf = lopdf::Document::load(root.join(filename)).unwrap();
        assert_eq!(pdf.get_pages().len(), expected);
    }
}
