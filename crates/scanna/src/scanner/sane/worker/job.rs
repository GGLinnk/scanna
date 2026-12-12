use super::{
    Acquisition, ImportBatch, Outcome, SaneWorker, ScanPreview, ScanRequest, ScannerError,
    defaults::{FRAME, OUTCOME, POLL, REQUEST_BYTES, STOP_GRACE},
    packets, program,
};
use std::{
    fs::{self, File},
    io::{self, Write},
    process::{Child, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

struct Job {
    child: Child,
    directory: tempfile::TempDir,
}

impl Drop for Job {
    fn drop(&mut self) {
        // Never release the device reservation or remove staging files under a running driver.
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            drop(self.child.stdin.take());
            let _ = program::wait(&mut self.child, STOP_GRACE, POLL);
        }
    }
}

impl SaneWorker {
    pub(in crate::scanner::sane) fn acquire(
        &self,
        request: ScanRequest,
        cancel: &AtomicBool,
        preview: ScanPreview,
    ) -> Result<Acquisition, ScannerError> {
        let mut batch = ImportBatch::default();
        if cancel.load(Ordering::Relaxed) {
            return Ok(super::super::finish(batch, cancel, None));
        }
        let mut job = Job::start(self, &request).map_err(ScannerError::Start)?;
        let issue = match job.receive(&mut batch, &preview, cancel, self.idle) {
            Ok(outcome) => outcome,
            Err(error) => Some(error),
        };
        Ok(super::super::finish(batch, cancel, issue))
    }
}

impl Job {
    fn start(worker: &SaneWorker, request: &ScanRequest) -> io::Result<Self> {
        let mut bytes = serde_json::to_vec(request)?;
        bytes.push(b'\n');
        if bytes.len() as u64 > REQUEST_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "SANE request is too large",
            ));
        }
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(super::defaults::DIRECTORY_MODE));
        }
        let directory = builder.prefix("scanna-transfer-").tempdir()?;
        let mut command = program::prepare(&worker.executable);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        if let Some(path) = super::super::windows::selected() {
            command.arg("--sane-library").arg(path);
        }
        let child = command
            .arg(SaneWorker::COMMAND)
            .current_dir(directory.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let mut job = Self { child, directory };
        let input = job.child.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        input.write_all(&bytes)?;
        Ok(job)
    }

    fn receive(
        &mut self,
        batch: &mut ImportBatch,
        preview: &ScanPreview,
        cancel: &AtomicBool,
        idle: Duration,
    ) -> Result<Option<ScannerError>, ScannerError> {
        let mut progress = Instant::now();
        let mut stop = None;
        let mut timed_out = false;
        let mut exited: Option<bool> = None;
        let frame = self.directory.path().join(FRAME);
        loop {
            if exited.is_none() && stop.is_none() && cancel.load(Ordering::Relaxed) {
                drop(self.child.stdin.take());
                stop = Some(Instant::now());
            }
            if exited.is_none() && stop.is_some_and(|start: Instant| start.elapsed() >= STOP_GRACE)
            {
                let _ = self.child.kill();
                exited = Some(self.child.wait().map_err(ScannerError::Start)?.success());
            }
            if let Some(image) = packets::take_frame(&frame) {
                preview.update(|| Some(image));
                progress = Instant::now();
            }
            // Read published pages even after a crash or a forced stop.
            let path = self
                .directory
                .path()
                .join(packets::page_name(batch.pages.len()));
            if path.try_exists().map_err(ScannerError::Start)? {
                let (image, dpi) = packets::read_page(&path)?;
                preview.finish_page(|| {
                    Some(crate::scanner::acquisition::preview::sample_page(&image))
                });
                super::super::append(batch, preview, image, dpi)?;
                fs::remove_file(path).map_err(ScannerError::Start)?;
                progress = Instant::now();
                continue;
            }
            if let Some(success) = exited {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                if timed_out || !success {
                    return Err(ScannerError::Interrupted);
                }
                let file = File::open(self.directory.path().join(OUTCOME))
                    .map_err(|_| ScannerError::Interrupted)?;
                let outcome: Outcome =
                    serde_json::from_reader(file).map_err(|_| ScannerError::Interrupted)?;
                return Ok(outcome.issue());
            }
            if let Some(status) = self.child.try_wait().map_err(ScannerError::Start)? {
                exited = Some(status.success());
                continue;
            }
            if stop.is_none() && !idle.is_zero() && progress.elapsed() >= idle {
                timed_out = true;
                drop(self.child.stdin.take());
                stop = Some(Instant::now());
            }
            std::thread::sleep(POLL);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use image::DynamicImage;
    use std::{process::Command, sync::mpsc};

    #[test]
    fn stalled_drivers_release_the_job_and_keep_every_published_page() {
        for canceled in [true, false] {
            let directory = tempfile::tempdir().unwrap();
            let root = directory.path().to_owned();
            for index in 0..2 {
                let image = DynamicImage::new_rgb8(48 + index as u32, 32);
                packets::send_page(&root.join(packets::page_name(index)), image, Some(300))
                    .unwrap();
            }
            fs::write(root.join("unfinished"), b"partial raster").unwrap();
            let (send, receive) = mpsc::channel();
            let preview = ScanPreview::new(|_| {}).on_page(move |page| {
                send.send((page.dimensions(), page.dpi())).unwrap();
            });
            // This process never reads the cancellation pipe and cannot touch a scanner.
            let child = Command::new("/bin/sleep")
                .arg("30")
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            let mut job = Job { child, directory };
            let mut batch = ImportBatch::default();
            let cancel = AtomicBool::new(canceled);
            let idle = if canceled { Duration::ZERO } else { POLL };
            let started = Instant::now();
            let outcome = job.receive(&mut batch, &preview, &cancel, idle);
            assert!(started.elapsed() < Duration::from_secs(10));
            if canceled {
                assert!(matches!(outcome, Ok(None)));
            } else {
                assert!(matches!(outcome, Err(ScannerError::Interrupted)));
            }
            assert!(job.child.try_wait().unwrap().is_some());
            assert_eq!(batch.pages.len(), 2);
            assert_eq!(receive.try_recv().unwrap(), ([48, 32], Some([300., 300.])));
            assert_eq!(receive.try_recv().unwrap(), ([49, 32], Some([300., 300.])));
            assert!(receive.try_recv().is_err());
            drop(job);
            assert!(!root.exists());
        }
    }
}
