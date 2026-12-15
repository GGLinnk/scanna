//! Job overrides must not change the stored profile or its other encoders.

use super::{run, success, support};
use scanna::Page;
use std::fs;

#[test]
fn jpeg_xl_quality_supports_old_profiles_and_independent_job_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let profile = br#"{"profiles":{
        "Old":{"export":{"jpeg_quality":74}},
        "Draft":{"export":{"jpeg_quality":74,"jpeg_xl_quality":40}}
    }}"#;
    fs::write(root.join("settings.json"), profile).unwrap();
    let original = image::GrayImage::from_fn(113, 79, |x, y| image::Luma([(x + y * 13) as u8]));
    original.save(root.join("page.png")).unwrap();
    let base = [
        "--config",
        "settings.json",
        "convert",
        "page.png",
        "--profile",
    ];
    let mut automatic = Vec::new();
    let mut draft = Vec::new();
    for (name, flags, lossless) in [
        ("old", &["Old"][..], true),
        ("saved", &["Draft"], false),
        ("generic", &["Old", "--quality", "40"], false),
        ("exact", &["Draft", "--quality", "100"], true),
        ("auto", &["Draft", "--quality", "auto"], true),
        (
            "override",
            &["Old", "--quality", "auto", "--jxl-quality", "40"],
            false,
        ),
        (
            "reset",
            &["Draft", "--jxl-quality", "auto", "--quality", "40"],
            true,
        ),
    ] {
        let file = format!("{name}.jxl");
        success(root, &[&base[..], flags, &["-o", &file]].concat(), b"");
        let bytes = fs::read(root.join(file)).unwrap();
        let rendered = Page::from_encoded(&bytes, name.into())
            .unwrap()
            .render()
            .unwrap();
        assert_eq!(rendered.to_luma8() == original, lossless, "{name}");
        let expected = if lossless { &mut automatic } else { &mut draft };
        if expected.is_empty() {
            *expected = bytes;
        } else {
            assert_eq!(*expected, bytes, "{name}");
        }
    }
    let status = support::client()
        .current_dir(root)
        .env("SCANNA_JXL_QUALITY", "40")
        .args(base)
        .args(["Old", "-o", "env.jxl"])
        .output()
        .unwrap();
    assert!(status.status.success());
    assert_eq!(fs::read(root.join("env.jxl")).unwrap(), draft);
    for invalid in ["0", "101", "lossless"] {
        let args = [
            &base[..],
            &["Old", "--jxl-quality", invalid, "-o", "invalid.jxl"],
        ]
        .concat();
        assert!(!run(root, &args, b"").status.success());
        assert!(!root.join("invalid.jxl").exists());
    }
    assert_eq!(fs::read(root.join("settings.json")).unwrap(), profile);
}
