//! Physical scan dimensions belong to the acquisition, before any software crops.

use super::{fs, run, success};
use scanna::{ImportBatch, PaperFormat, ScanArea, Scanner, scanner};

#[test]
fn the_flatbed_keeps_a_landscape_sheet_when_the_group_changes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    success(
        root,
        &[
            "scan",
            "--device",
            "sample",
            "--series",
            "2",
            "--scan-area",
            "12.7,0,A6-landscape",
            "--group",
            "Before",
            "--keep-tiff-groups",
            "-o",
            "series.tiff",
        ],
        b"group After\n\n",
    );
    let result = ImportBatch::from_paths(vec![root.join("series.tiff")]);
    assert!(result.failures.is_empty());
    assert_eq!(result.pages.len(), 2);
    success(root, &["scan", "--device", "sample", "-o", "full.png"], b"");
    let image = image::open(root.join("full.png")).unwrap();
    let expected = image.crop_imm(75, 0, 874, 620).to_rgb8();
    for (page, group) in result.pages.iter().zip(["Before", "After"]) {
        assert_eq!(page.group(), Some(group));
        assert_eq!(page.render().unwrap().to_rgb8(), expected);
    }
}

#[test]
fn pixel_input_uses_the_negotiated_resolution_and_never_rewrites_the_profile() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let scanner = Scanner::sample();
    let source = &scanner::sources(&scanner).unwrap()[0];
    let mut request = source.request(&scanner, source.defaults(), false).unwrap();
    request.area = Some(ScanArea::from_paper(PaperFormat::A6).unwrap().transposed());
    let saved =
        serde_json::to_vec(&serde_json::json!({"profiles":{"Cards":{"request":request}}})).unwrap();
    fs::write(root.join("settings.json"), &saved).unwrap();
    for (file, args, size) in [
        ("saved.png", &["--dpi", "300"][..], (1748, 1240)),
        ("bed.png", &["--full-bed"][..], (1320, 820)),
        (
            "window.png",
            &["--dpi", "96", "--scan-area", "7,9,271,125px"][..],
            (271, 125),
        ),
    ] {
        success(
            root,
            &[
                &["--config", "settings.json", "scan", "--profile", "Cards"][..],
                args,
                &["-o", file],
            ]
            .concat(),
            b"",
        );
        assert_eq!(image::image_dimensions(root.join(file)).unwrap(), size);
    }
    success(
        root,
        &[
            "--config",
            "settings.json",
            "plugin",
            "--no-probe",
            "--profile",
            "Cards",
            "--dpi",
            "96",
            "--scan-area",
            "7,9,271,125px",
            "-o",
            "host.png",
        ],
        b"",
    );
    assert_eq!(
        fs::read(root.join("host.png")).unwrap(),
        fs::read(root.join("window.png")).unwrap()
    );
    assert_eq!(fs::read(root.join("settings.json")).unwrap(), saved);
}

#[test]
fn invalid_or_oversized_areas_do_not_replace_prior_output() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keep.pdf");
    fs::write(&path, b"saved document").unwrap();
    for area in [
        "A4",
        "A6",
        "-1,2,A6-landscape",
        "0,0,20,0px",
        "1311,0,10,1px",
    ] {
        let out = run(
            dir.path(),
            &[
                "scan",
                "--device",
                "sample",
                "--scan-area",
                area,
                "-o",
                "keep.pdf",
            ],
            b"",
        );
        assert!(!out.status.success(), "{area}");
        assert_eq!(fs::read(&path).unwrap(), b"saved document");
    }
}

#[test]
fn acquisition_overrides_set_one_axis_before_resizing_the_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let scan = |args: &[&str], name: &str| {
        success(
            root,
            &[&["scan", "--device", "sample"][..], args, &["-o", name]].concat(),
            b"",
        );
        image::open(root.join(name)).unwrap().to_rgb8()
    };
    let original = scan(&[], "bed.png");
    for (args, file, bounds) in [
        (&["--scan-width", "600"][..], "column.png", [0, 0, 600, 820]),
        (
            &["--scan-height", "25.4mm"][..],
            "row.png",
            [0, 0, 1320, 150],
        ),
        (
            &[
                "--scan-area",
                "12.7,0,a6-landscape",
                "--scan-width",
                "300px",
            ][..],
            "sheet.png",
            [75, 0, 300, 620],
        ),
        (
            &["--scan-area", "12.7,25.4,max,25.4"][..],
            "offset.png",
            [75, 150, 1245, 150],
        ),
        (
            &["--scan-area", "12.7,0,a6-landscape", "--scan-height", "max"][..],
            "override.png",
            [75, 0, 874, 820],
        ),
    ] {
        let [x, y, width, height] = bounds;
        let result = scan(args, file);
        assert_eq!(result.dimensions(), (width, height));
        assert_eq!(
            result,
            image::imageops::crop_imm(&original, x, y, width, height).to_image()
        );
    }
    let resized = scan(&["--scan-width", "600", "--height", "410"], "resized.png");
    assert_eq!(resized.dimensions(), (300, 410));
}

#[test]
fn a_profile_keeps_the_other_axis_and_the_host_obeys_the_same_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let scanner = Scanner::sample();
    let source = &scanner::sources(&scanner).unwrap()[0];
    let mut request = source.request(&scanner, source.defaults(), false).unwrap();
    request.area = Some(ScanArea {
        left: 12.7,
        top: 0.,
        width: 50.8,
        height: ScanArea::TO_EDGE,
    });
    let saved =
        serde_json::to_vec(&serde_json::json!({"profiles":{"Strip":{"request":request}}})).unwrap();
    fs::write(root.join("parameters.json"), &saved).unwrap();
    for (file, args, size) in [
        ("saved.png", &["scan"][..], (300, 820)),
        (
            "wider.png",
            &["scan", "--scan-width", "max"][..],
            (1245, 820),
        ),
        (
            "shorter.png",
            &["scan", "--scan-height", "80"][..],
            (300, 80),
        ),
        (
            "host.png",
            &["plugin", "--no-probe", "--scan-height", "80"][..],
            (300, 80),
        ),
        (
            "full.png",
            &["scan", "--full-bed", "--scan-height", "80"][..],
            (1320, 80),
        ),
    ] {
        success(
            root,
            &[
                &["--config", "parameters.json"][..],
                args,
                &["--profile", "Strip", "-o", file],
            ]
            .concat(),
            b"",
        );
        assert_eq!(
            image::image_dimensions(root.join(file)).unwrap(),
            size,
            "{file}"
        );
    }
    assert_eq!(
        fs::read(root.join("shorter.png")).unwrap(),
        fs::read(root.join("host.png")).unwrap()
    );
    assert_eq!(fs::read(root.join("parameters.json")).unwrap(), saved);
}

#[test]
fn invalid_axes_cannot_broaden_the_request_or_replace_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("saved.pdf");
    fs::write(&file, b"original").unwrap();
    for args in [
        ["--scan-width", "0"],
        ["--scan-width", "-1"],
        ["--scan-height", "NaNmm"],
        ["--scan-width", "600.4px"],
        ["--scan-width", "1321"],
        ["--scan-height", "821"],
        ["--scan-area", "224,0,max,25"],
        ["--scan-area", "0,0,3.4028235e38,10"],
    ] {
        let output = run(
            root,
            &[
                "scan",
                "--device",
                "sample",
                args[0],
                args[1],
                "-o",
                "saved.pdf",
            ],
            b"",
        );
        assert!(!output.status.success(), "{args:?}");
        assert_eq!(fs::read(&file).unwrap(), b"original");
    }
}
