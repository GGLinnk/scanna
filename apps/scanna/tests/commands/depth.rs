use super::success;
use image::{ImageBuffer, Luma, Rgb};

#[test]
fn a_neutral_curve_preserves_a_file_scan_from_capture_to_tiff() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let ramp = ImageBuffer::from_fn(256, 256, |x, y| Luma([(x + y * 256) as u16]));
    ramp.save(root.join("gray.png")).unwrap();
    success(
        root,
        &[
            "--config",
            "isolated.json",
            "scan",
            "--device",
            &format!("file:{}", root.join("gray.png").display()),
            "--curves",
            "64:64,127:127,238:238",
            "-o",
            "scan.tiff",
        ],
        b"",
    );
    let result = image::open(root.join("scan.tiff")).unwrap();
    assert!(
        result.as_luma16() == Some(&ramp),
        "Wrong depth or pixel data"
    );
}

#[test]
fn applying_channels_before_export_keeps_low_bytes_in_png_and_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let scan = ImageBuffer::from_fn(12, 4, |x, y| Rgb([1200 + x as u16, 2000 + y as u16, 3150]));
    scan.save(root.join("rgb.png")).unwrap();
    for filename in ["out.png", "out.pdf"] {
        success(
            root,
            &[
                "--config",
                "isolated.json",
                "convert",
                "rgb.png",
                "--channels",
                "1,0,-1",
                "--brightness",
                "1",
                "-o",
                filename,
            ],
            b"",
        );
    }
    let png = image::open(root.join("out.png")).unwrap();
    let rgb = png.as_rgb16().unwrap();
    for (x, y, px) in rgb.enumerate_pixels() {
        assert_eq!(px.0, [1714 + x as u16, 2257 + y as u16, 3150]);
    }
    let pdf = lopdf::Document::load(root.join("out.pdf")).unwrap();
    let images = pdf.get_page_images(pdf.get_pages()[&1]).unwrap();
    assert_eq!(images[0].bits_per_component, Some(16));
    assert_eq!(images[0].filters.as_ref().unwrap(), &["FlateDecode"]);
}
