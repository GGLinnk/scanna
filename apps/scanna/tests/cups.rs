//! Verify CUPS submission on an isolated Unix socket with a stopped, temporary queue.

#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::fs::FileTypeExt,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const APP: &str = env!("CARGO_BIN_EXE_scanna");

struct Scheduler(Child);

impl Drop for Scheduler {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn command(program: &str, root: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(root)
        .env("HOME", root.join("home"))
        .env("LC_ALL", "C")
        .env("CUPS_SERVER", root.join("run/test.sock"))
        .env_remove("LPDEST")
        .env_remove("PRINTER")
        .stdin(Stdio::null());
    command
}

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?} failed with {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn wait_until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(12);
    while !ready() {
        assert!(Instant::now() < deadline, "CUPS did not become ready");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn start(root: &Path) -> Scheduler {
    for subdir in ["run", "log", "spool/tmp", "etc/ssl", "cache", "home"] {
        fs::create_dir_all(root.join(subdir)).unwrap();
    }
    let base = root.display();
    fs::write(
        root.join("etc/cups-files.conf"),
        format!(
            "ServerRoot {base}/etc
ServerKeychain {base}/etc/ssl
AccessLog {base}/log/access
ErrorLog {base}/log/error
PageLog {base}/log/pages
Printcap {base}/run/printcap
StateDir {base}/run
CacheDir {base}/cache
TempDir {base}/spool/tmp
RequestRoot {base}/spool
"
        ),
    )
    .unwrap();
    fs::write(
        root.join("etc/cupsd.conf"),
        format!(
            "Listen {base}/run/test.sock
Browsing No
WebInterface No
DefaultShared No
DirtyCleanInterval 1
PreserveJobFiles Yes
"
        ),
    )
    .unwrap();

    let mut server = Scheduler(
        command("/usr/sbin/cupsd", root)
            .arg("-f")
            .arg("-c")
            .arg(root.join("etc/cupsd.conf"))
            .arg("-s")
            .arg(root.join("etc/cups-files.conf"))
            .spawn()
            .unwrap(),
    );
    wait_until(|| {
        assert!(server.0.try_wait().unwrap().is_none(), "CUPS exited early");
        root.join("run/test.sock")
            .symlink_metadata()
            .is_ok_and(|info| info.file_type().is_socket())
    });
    server
}

#[test]
#[ignore = "Requires an unprivileged user, cups-daemon and cups-client"]
fn duplex_capture_submits_two_pages_with_the_requested_queue_options() {
    assert_ne!(run(Command::new("id").arg("-u")).trim(), "0");
    let directory = tempfile::Builder::new()
        .prefix("scanna-cups-")
        .tempdir_in("/tmp")
        .unwrap();
    let root = directory.path();
    let _server = start(root);
    let socket = root.join("run/test.sock");
    let target = socket.to_str().unwrap();
    let queue = format!("ScannaTest{}", std::process::id());

    // Refuse to create a test queue unless the client confirms our private endpoint.
    assert_eq!(run(command("lpstat", root).arg("-H")).trim(), target);
    let admin = |program| {
        let mut cmd = command(program, root);
        cmd.args(["-h", target]);
        cmd
    };
    run(admin("/usr/sbin/lpadmin").args(["-p", &queue, "-v", "socket://127.0.0.1:9", "-m", "raw"]));
    run(admin("/usr/sbin/cupsaccept").arg(&queue));
    assert!(run(admin("lpstat").args(["-p", &queue])).contains("disabled"));
    assert_eq!(run(command(APP, root).arg("printers")).trim(), queue);
    let status = || run(command(APP, root).args(["printers", "--status"]));
    assert!(status().starts_with(&format!("{queue}\tStopped\t")));
    run(admin("/usr/sbin/cupsreject").arg(&queue));
    assert!(status().starts_with(&format!("{queue}\tNot accepting jobs\t")));
    let blocked = command(APP, root)
        .args([
            "--config",
            "home/isolated.json",
            "scan",
            "--device",
            "file:missing.png",
            "--print-to",
            &queue,
        ])
        .output()
        .unwrap();
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("not accepting jobs"));
    assert!(run(admin("lpstat").args(["-o", &queue])).trim().is_empty());
    run(admin("/usr/sbin/cupsaccept").arg(&queue));
    assert!(status().starts_with(&format!("{queue}\tStopped\t")));
    let output = run(command(APP, root).args([
        "--config",
        "home/isolated.json",
        "scan",
        "--device",
        "sample",
        "--source",
        "duplex",
        "--pages",
        "2",
        "--print-to",
        &queue,
        "--copies",
        "2",
        "--orientation",
        "landscape",
    ]));
    assert_eq!(output.trim(), "Print job 1");
    assert!(run(admin("lpstat").args(["-o", &queue])).contains(&format!("{queue}-1")));
    let pdf = lopdf::Document::load(root.join("spool/d00001-001")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);

    // The second job must include only the selected source page.
    run(command(APP, root).args([
        "--config",
        "home/isolated.json",
        "scan",
        "--device",
        "sample",
        "--source",
        "duplex",
        "--pages",
        "2",
        "-o",
        "input.tiff",
    ]));
    let convert = |list: &str| {
        let mut job = command(APP, root);
        job.args([
            "--config",
            "home/isolated.json",
            "convert",
            "input.tiff",
            "--select-pages",
            list,
            "--print-to",
            &queue,
        ]);
        job
    };
    let invalid = convert("1,3").output().unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("from 1 to 2"));
    assert_eq!(run(admin("lpstat").args(["-o", &queue])).lines().count(), 1);
    assert_eq!(run(&mut convert("2,2")).trim(), "Print job 2");
    let selected = lopdf::Document::load(root.join("spool/d00002-001")).unwrap();
    assert_eq!(selected.get_pages().len(), 1);

    // Check the saved IPP job attributes, including each binary length and value.
    let control = root.join("spool/c00001");
    wait_until(|| control.metadata().is_ok_and(|info| info.len() > 0));
    let bytes = fs::read(control).unwrap();
    for attribute in [
        b"copies\x00\x04\x00\x00\x00\x02".as_slice(),
        b"orientation-requested\x00\x04\x00\x00\x00\x04",
        b"print-scaling\x00\x03fit",
    ] {
        assert!(bytes.windows(attribute.len()).any(|data| data == attribute));
    }
}
