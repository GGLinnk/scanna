use super::{
    Acquisition, ImportBatch, Outcome, SanePageLimit, SaneWorker, ScanPreview, ScanRequest,
    ScannerError,
    defaults::{ACCEPTED, FRAME, INPUT, OUTCOME, POLL, REQUEST_BYTES, STOP_GRACE},
    packets, program,
};
use std::{
    fs,
    io::{self, Write},
    process::{Child, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(super) struct Job {
    pub(super) child: Child,
    pub(super) directory: tempfile::TempDir,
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
        limit: SanePageLimit,
    ) -> Result<Acquisition, ScannerError> {
        let mut batch = ImportBatch::default();
        if cancel.load(Ordering::Relaxed) {
            return Ok(super::super::finish(batch, &preview, cancel, None));
        }
        let policy = preview.usage().ok_or(ScannerError::Interrupted)?.policy();
        let mut job = Job::start(self, &request, limit, policy).map_err(ScannerError::Start)?;
        let issue = match job.receive(&mut batch, &preview, cancel, self.idle, limit) {
            Ok(outcome) => outcome,
            Err(error) => Some(error),
        };
        Ok(super::super::finish(batch, &preview, cancel, issue))
    }
}

impl Job {
    fn start(
        worker: &SaneWorker,
        request: &ScanRequest,
        limit: SanePageLimit,
        policy: (crate::ScanLimits, crate::PageLimits, bool),
    ) -> io::Result<Self> {
        let bytes = Self::request(&(request, limit, policy))?;
        let mut job = Self::spawn(worker, "scanna-transfer-", Stdio::piped())?;
        let input = job.child.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        input.write_all(&bytes)?;
        Ok(job)
    }

    pub(super) fn request(value: &impl serde::Serialize) -> io::Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec(value)?;
        bytes.push(b'\n');
        if bytes.len() as u64 > REQUEST_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "SANE request is too large",
            ));
        }
        Ok(bytes)
    }

    pub(super) fn spawn(worker: &SaneWorker, prefix: &str, input: Stdio) -> io::Result<Self> {
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(super::defaults::DIRECTORY_MODE));
        }
        let directory = builder.prefix(prefix).tempdir()?;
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
            .stdin(input)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self { child, directory })
    }

    pub(super) fn wait_for_unload(&mut self) -> Result<(), ScannerError> {
        // The device is closed. Limit the wait for sane_exit even with no transfer deadline.
        match program::wait(&mut self.child, STOP_GRACE, POLL) {
            Ok(status) if status.success() => Ok(()),
            Ok(_) => Err(ScannerError::Interrupted),
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                // The caller still checks the published result after the process is reaped.
                if self
                    .child
                    .try_wait()
                    .map_err(ScannerError::Start)?
                    .is_some()
                {
                    Ok(())
                } else {
                    Err(ScannerError::Interrupted)
                }
            }
            Err(error) => Err(ScannerError::Start(error)),
        }
    }

    fn receive(
        &mut self,
        batch: &mut ImportBatch,
        preview: &ScanPreview,
        cancel: &AtomicBool,
        idle: Duration,
        limit: SanePageLimit,
    ) -> Result<Option<ScannerError>, ScannerError> {
        let mut progress = Instant::now();
        let mut stop = None;
        let mut timed_out = false;
        let mut exited = None;
        let report = self.directory.path().join(OUTCOME);
        let input = self.directory.path().join(INPUT);
        let frame = self.directory.path().join(FRAME);
        loop {
            if exited.is_none() && stop.is_none() && cancel.load(Ordering::Relaxed) {
                drop(self.child.stdin.take());
                stop = Some(Instant::now());
            }
            if exited.is_none() && stop.is_some_and(|start: Instant| start.elapsed() >= STOP_GRACE)
            {
                let _ = self.child.kill();
                self.child.wait().map_err(ScannerError::Start)?;
                exited = Some(Err(ScannerError::Interrupted));
            }
            if let Some(image) = packets::take_frame(&frame) {
                preview.update(|| Some(image));
                progress = Instant::now();
            }
            // Read published pages even after a crash or a forced stop.
            let path = self
                .directory
                .path()
                .join(packets::page_name(preview.received(batch)));
            if path.try_exists().map_err(ScannerError::Start)? {
                let (image, dpi) = packets::read_page(&path, limit, preview)?;
                preview.finish_page(|| {
                    Some(crate::scanner::acquisition::preview::sample_page(&image))
                });
                super::super::append(batch, preview, image, dpi)?;
                fs::remove_file(path).map_err(ScannerError::Start)?;
                // A consumer can cancel during delivery. Keep draining published pages
                // after a stop or exit without asking the driver for another side.
                if exited.is_none()
                    && stop.is_none()
                    && !cancel.load(Ordering::Acquire)
                    && let Some(input) = self.child.stdin.as_mut()
                {
                    input.write_all(&[ACCEPTED]).map_err(ScannerError::Start)?;
                }
                progress = Instant::now();
                continue;
            }
            if let Some(result) = exited {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                if timed_out {
                    return Err(ScannerError::DriverIdle);
                }
                result?;
                return Outcome::read(&report, preview.received(batch));
            }
            if let Some(status) = self.child.try_wait().map_err(ScannerError::Start)? {
                exited = Some(if status.success() {
                    Ok(())
                } else {
                    Err(ScannerError::Interrupted)
                });
                continue;
            }
            if stop.is_none() && report.try_exists().map_err(ScannerError::Start)? {
                exited = Some(self.wait_for_unload());
                continue;
            }
            if stop.is_none() && !idle.is_zero() {
                // Consume each input notification once, including reads before the first preview.
                if fs::remove_file(&input).is_ok() {
                    progress = Instant::now();
                } else if progress.elapsed() >= idle {
                    timed_out = true;
                    drop(self.child.stdin.take());
                    stop = Some(Instant::now());
                }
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
    fn a_stalled_unload_after_device_close_keeps_the_confirmed_result() {
        let directory = tempfile::tempdir().unwrap();
        let image = DynamicImage::new_luma8(590, 295);
        packets::send_page(
            &directory.path().join(packets::page_name(0)),
            image,
            Some(300),
        )
        .unwrap();
        Outcome::Complete
            .publish(&directory.path().join(OUTCOME), 1)
            .unwrap();
        let child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let mut job = Job { child, directory };
        let mut batch = ImportBatch::default();
        let started = Instant::now();
        let result = job.receive(
            &mut batch,
            &ScanPreview::new(|_| {}),
            &AtomicBool::new(false),
            Duration::ZERO,
            SanePageLimit::DEFAULT,
        );
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(matches!(result, Ok(None)));
        assert!(job.child.try_wait().unwrap().is_some());
        assert_eq!(batch.pages.len(), 1);
        assert_eq!(batch.pages[0].dimensions(), [590, 295]);
    }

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
            packets::input_notifier(root.join(INPUT))();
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
            let outcome = job.receive(&mut batch, &preview, &cancel, idle, SanePageLimit::DEFAULT);
            assert!(started.elapsed() < Duration::from_secs(10));
            if canceled {
                assert!(matches!(outcome, Ok(None)));
            } else {
                assert!(matches!(outcome, Err(ScannerError::DriverIdle)));
                assert!(!root.join(INPUT).exists());
                assert!(!cancel.load(Ordering::Relaxed));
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
