//! Check the system SANE interface using only its test backend.

#![cfg(target_os = "linux")]

mod support;

use std::{fs, path::Path, process::Command};

fn capture(root: &Path, args: &[&str]) {
    let output = support::client()
        .current_dir(root)
        .env("SANE_CONFIG_DIR", root)
        .env("SCANNA_SANE_IDLE_SECONDS", "10")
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

#[test]
#[ignore = "Requires libsane and the SANE test backend"]
fn partial_input_keeps_the_scan_alive_before_the_first_preview_row() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("dll.conf"), b"test\n").unwrap();
    // Solid white arrives in 64 KiB buffers, each delayed by 180 ms.
    // The single 16-bit RGB row takes nine buffers to complete.
    fs::write(
        root.join("test.conf"),
        r#"geometry_max 9800.0
geometry_quant 0.1
mode Color
depth 16
resolution 254
test-picture "Solid white"
read-limit true
read-limit-size 16384
read-delay true
read-delay-duration 180000
"#,
    )
    .unwrap();
    capture(
        root,
        &[
            "--source",
            "Flatbed",
            "--dpi",
            "254",
            "--scan-area",
            "0,0,9200,0.1",
            "--color",
            "rgb",
            "--sane-idle-seconds",
            "1",
            "-o",
            "line.png",
        ],
    );
    let line = image::open(root.join("line.png")).unwrap();
    assert_eq!(line.color(), image::ColorType::Rgb16);
    assert_eq!(line.height(), 1);
    assert!(line.width().abs_diff(92_000) <= 1);
    assert!(line.as_bytes().iter().all(|sample| *sample == u8::MAX));
}

#[test]
#[ignore = "Requires libsane and the SANE test backend"]
fn the_far_edge_keeps_the_fractional_limit_of_each_sane_axis() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("dll.conf"), b"test\n").unwrap();
    fs::write(
        root.join("test.conf"),
        b"geometry_max 182.5\ngeometry_quant 0.5\n",
    )
    .unwrap();
    for (name, axis, pixels, width, height) in [
        ("width.png", "--scan-width", "500", 500, 1750),
        ("height.png", "--scan-height", "25mm", 1800, 250),
    ] {
        capture(
            root,
            &[
                "--scan-area",
                "2.5,7.5,max,max",
                "--dpi",
                "254",
                axis,
                pixels,
                "-o",
                name,
            ],
        );
        let (w, h) = image::image_dimensions(root.join(name)).unwrap();
        assert!(
            w.abs_diff(width) <= 1 && h.abs_diff(height) <= 1,
            "{name} {w} × {h}"
        );
    }
}

#[test]
#[ignore = "Requires libsane and the SANE test backend"]
fn one_bit_color_matches_separate_planes_across_scanline_padding() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("dll.conf"), b"test\n").unwrap();
    let config = "mode Color\ndepth 1\nresolution 50\ntest-picture \"Color pattern\"\n";
    let scan = |name: &str, extra: &str| {
        fs::write(root.join("test.conf"), format!("{config}{extra}")).unwrap();
        capture(root, &["--source", "Flatbed", "-o", name]);
        image::open(root.join(name)).unwrap().into_rgb8()
    };
    let packed = scan("packed.png", "three-pass false\n");
    let separate = scan("planes.png", "three-pass true\nthree-pass-order GBR\n");
    assert!(!packed.width().is_multiple_of(u8::BITS));
    assert_eq!(packed.dimensions(), separate.dimensions());
    let colors: std::collections::BTreeSet<_> = separate.pixels().map(|pixel| pixel.0).collect();
    assert_eq!(colors.len(), 8);
    for (x, y, pixel) in packed.enumerate_pixels() {
        assert_eq!(pixel, separate.get_pixel(x, y), "Pixel at {x},{y}");
    }
}

fn signal_transfer_child(
    app: &std::process::Child,
    root: &Path,
    signal: &str,
) -> std::path::PathBuf {
    use procfs::process::Process;

    // Linux lists children on the thread that started the driver.
    let parent = Process::new(app.id().try_into().unwrap()).unwrap();
    let children: Vec<_> = parent
        .tasks()
        .unwrap()
        .flat_map(|task| task.unwrap().children().unwrap())
        .collect();
    let [pid] = children.as_slice() else {
        panic!("Expected one transfer process for the test job, got {children:?}");
    };
    let worker = Process::new((*pid).try_into().unwrap()).unwrap();
    assert_eq!(worker.stat().unwrap().ppid, parent.pid);
    let executable = Path::new(env!("CARGO_BIN_EXE_scanna"))
        .canonicalize()
        .unwrap();
    assert_eq!(worker.exe().unwrap(), executable);
    assert_eq!(worker.cwd().unwrap().parent(), Some(root));
    assert!(
        worker
            .cmdline()
            .unwrap()
            .iter()
            .any(|arg| arg == scanna::SaneWorker::COMMAND)
    );
    assert!(
        Command::new("/bin/kill")
            .args([signal, &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
    std::path::PathBuf::from(format!("/proc/{pid}"))
}

fn snapshot_count(root: &Path) -> usize {
    fs::read_dir(root)
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))
        .count()
}

fn published_pages(root: &Path, worker: &Path) -> usize {
    use std::time::{Duration, Instant};

    let deadline = Instant::now() + Duration::from_secs(1);
    while !fs::read_to_string(worker.join("status"))
        .unwrap()
        .lines()
        .any(|line| line.split_whitespace().take(2).eq(["State:", "T"]))
    {
        assert!(Instant::now() < deadline, "Transfer did not stop");
        std::thread::sleep(Duration::from_millis(1));
    }

    // The parent removes a numbered packet only after creating its snapshot.
    // Read the highest published number first so a handoff cannot lose or double count a page.
    let directory = fs::read_link(worker.join("cwd")).unwrap();
    assert_eq!(directory.parent(), Some(root));
    let last = fs::read_dir(directory)
        .unwrap()
        .map(Result::unwrap)
        .filter_map(|entry| {
            let name = entry.file_name();
            let index = name.to_str()?.strip_prefix("page-")?;
            Some(index.parse::<usize>().unwrap() + 1)
        })
        .max()
        .unwrap_or_default();
    last.max(snapshot_count(root))
}

#[test]
#[ignore = "Requires Linux procfs and the SANE test backend"]
fn a_stalled_driver_preserves_the_original_and_recovers_completed_pages() {
    use std::{
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };
    for (interrupt, minimum) in [(false, 1), (true, 2)] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::write(root.join("dll.conf"), b"test\n").unwrap();
        fs::write(
            root.join("test.conf"),
            b"read-limit true\nread-limit-size 1024\nread-delay true\nread-delay-duration 8000\n",
        )
        .unwrap();
        let original = root.join("book.pdf");
        fs::write(&original, b"preserve").unwrap();
        let mut job = support::client()
            .current_dir(root)
            .env("SANE_CONFIG_DIR", root)
            .env("TMPDIR", root)
            .args([
                "--config",
                "isolated.json",
                "scan",
                "--device",
                "test:0",
                "--source",
                "Automatic Document Feeder",
                "--dpi",
                "150",
                "--pages",
                "0",
                "--progress",
                "--sane-idle-seconds",
                "2",
                "-o",
                "book.pdf",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let started = Instant::now();
        while snapshot_count(root) < minimum {
            assert!(job.try_wait().unwrap().is_none(), "No completed scan");
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "Fewer than {minimum} pages after 15 seconds"
            );
            thread::sleep(Duration::from_millis(2));
        }
        let worker = signal_transfer_child(&job, root, "-STOP");
        let published = published_pages(root, &worker);
        assert!(
            (minimum..10).contains(&published),
            "Stopped after {published} pages"
        );
        if interrupt {
            assert!(
                Command::new("/bin/kill")
                    .args(["-INT", &job.id().to_string()])
                    .status()
                    .unwrap()
                    .success()
            );
        }
        while job.try_wait().unwrap().is_none() {
            if started.elapsed() > Duration::from_secs(20) {
                signal_transfer_child(&job, root, "-KILL");
                let _ = job.wait();
                panic!("An isolated driver kept the application blocked");
            }
            thread::sleep(Duration::from_millis(20));
        }
        let output = job.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(if interrupt { 130 } else { 1 }));
        let diagnostics = String::from_utf8_lossy(&output.stderr);
        assert!(diagnostics.contains("Recovered"));
        assert_eq!(
            diagnostics.contains("No new scan data arrived before the deadline"),
            !interrupt,
            "{diagnostics}"
        );
        let reports: Vec<_> = diagnostics
            .lines()
            .filter(|message| message.starts_with("Received side "))
            .collect();
        assert_eq!(reports.len(), published, "{diagnostics}");
        for (index, report) in reports.iter().enumerate() {
            assert!(
                report.starts_with(&format!("Received side {} (", index + 1)),
                "{report}"
            );
        }
        assert_eq!(fs::read(&original).unwrap(), b"preserve");
        let recovered = lopdf::Document::load(root.join("book.recovered-1.pdf")).unwrap();
        assert_eq!(recovered.get_pages().len(), published);
        assert!(
            fs::read_dir(root)
                .unwrap()
                .all(|entry| entry.unwrap().path().is_file())
        );
    }
}

#[test]
#[ignore = "Requires libsane and the SANE test backend"]
fn the_worker_honors_the_sane_page_limit_before_publishing_a_large_side() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("dll.conf"), b"test\n").unwrap();
    fs::write(
        root.join("test.conf"),
        b"mode Color\ndepth 16\ntest-picture \"Solid white\"\n",
    )
    .unwrap();
    let output = root.join("side.png");
    fs::write(&output, b"saved document").unwrap();
    let image = [
        "--dpi",
        "254",
        "--scan-area",
        "0,0,50,50",
        "--color",
        "rgb",
        "-o",
        "side.png",
    ];
    let rejected = support::client()
        .current_dir(root)
        .env("SANE_CONFIG_DIR", root)
        .env("SCANNA_SANE_PAGE_MIB", "1")
        .args(["--config", "isolated.json", "scan", "--device", "test:0"])
        .args(image)
        .output()
        .unwrap();
    let message = String::from_utf8_lossy(&rejected.stderr);
    assert_eq!(rejected.status.code(), Some(1), "{message}");
    assert!(message.contains("SANE page exceeds 1 MiB"), "{message}");
    assert_eq!(fs::read(&output).unwrap(), b"saved document");
    capture(root, &[&image[..], &["--sane-page-mib", "2"]].concat());
    let saved = image::open(output).unwrap();
    assert_eq!(saved.color(), image::ColorType::Rgb16);
    assert!(saved.width().abs_diff(500) <= 1 && saved.height().abs_diff(500) <= 1);
    assert!(saved.as_bytes().iter().all(|sample| *sample == u8::MAX));
}
