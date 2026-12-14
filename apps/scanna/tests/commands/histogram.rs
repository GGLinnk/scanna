//! Reopen the console histogram independently of the application.

use super::run;
use serde_json::Value;

#[test]
fn each_selected_crop_reports_its_own_original_channel_depth() {
    let dir = tempfile::tempdir().unwrap();
    let image = image::ImageBuffer::from_fn(4, 3, |x, y| {
        let value = if x < 2 { 1024 + y as u16 } else { 65000 };
        image::Luma([value])
    });
    image.save(dir.path().join("spread.png")).unwrap();
    let result = run(
        dir.path(),
        &[
            "histogram",
            "spread.png",
            "spread.png",
            "--input-group",
            "Old",
            "--input-group",
            "Book",
            "--select-group",
            "Book",
            "--book-spread",
            "--rotate",
            "landscape",
        ],
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let records = String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    for (index, area) in records.iter().enumerate() {
        assert_eq!(area["page"], 1);
        assert_eq!(area["area"], index + 1);
        assert_eq!(area["group"], "Book");
        assert_eq!(area["width"], 3);
        assert_eq!(area["height"], 2);
        assert_eq!(area["pixels"], 6);
        assert_eq!(area["depth"], 16);
        for channel in ["luma", "red", "green", "blue"] {
            let bins = area[channel]["bins"].as_array().unwrap();
            assert_eq!(bins.len(), 65_536);
            assert_eq!(bins.iter().map(|n| n.as_u64().unwrap()).sum::<u64>(), 6);
            assert_eq!(bins[1025], if index == 0 { 2 } else { 0 });
            assert_eq!(bins[65000], if index == 1 { 6 } else { 0 });
        }
    }
}

#[test]
fn invalid_histogram_requests_fail_before_the_first_record() {
    let dir = tempfile::tempdir().unwrap();
    image::GrayImage::new(20, 12)
        .save(dir.path().join("page.png"))
        .unwrap();
    for invalid in [
        ["--select-pages", "1,3"],
        ["--page-region", "2=0,0,1,1"],
        ["--select-group", "Missing"],
        ["--region", "0.5,0,0.2,1"],
        ["--page-rotate", "1=40"],
    ] {
        let result = run(
            dir.path(),
            &["histogram", "page.png", invalid[0], invalid[1]],
            b"",
        );
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
}
