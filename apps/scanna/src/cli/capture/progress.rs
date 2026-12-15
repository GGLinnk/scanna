//! Report physical sides and committed files without blocking the driver or image writer.

mod event;

use event::Event;
use scanna::{PageCopies, ScanPreview};
use std::{
    io::{self, Write},
    path::Path,
    sync::mpsc,
    thread::{Builder, JoinHandle},
};

pub(in crate::cli) struct Progress {
    sender: mpsc::Sender<Event>,
    reporter: Option<JoinHandle<()>>,
}

impl Progress {
    pub(in crate::cli) fn start() -> io::Result<Self> {
        let (sender, events) = mpsc::channel();
        let reporter = Builder::new()
            .name("scanna-progress".into())
            .spawn(move || {
                let mut number = 0_usize;
                for event in events {
                    let result = match event {
                        Event::Side([width, height]) => {
                            number += 1;
                            writeln!(
                                io::stderr().lock(),
                                "Received side {number} ({width} x {height} px)."
                            )
                        }
                        Event::Saved(path) => report_copy(&path),
                        Event::Drained(ready) => {
                            let _ = ready.send(());
                            continue;
                        }
                        Event::Stop => break,
                    };
                    if result.is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            sender,
            reporter: Some(reporter),
        })
    }

    pub(super) fn observe(&self, preview: ScanPreview) -> ScanPreview {
        let sender = self.sender.clone();
        preview.on_page(move |page| {
            let _ = sender.send(Event::Side(page.dimensions()));
        })
    }

    pub(super) fn observe_copies(&self, copies: &PageCopies) -> PageCopies {
        let sender = self.sender.clone();
        copies.clone().on_saved(move |path| {
            let _ = sender.send(Event::Saved(path.to_owned()));
        })
    }

    // The next manual prompt must follow every path, even on the last transfer.
    fn drain(&self) {
        let (ready, wait) = mpsc::channel();
        if self.sender.send(Event::Drained(ready)).is_ok() {
            let _ = wait.recv();
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        // Finish queued messages after export, even if a driver still retains a callback.
        let _ = self.sender.send(Event::Stop);
        if let Some(reporter) = self.reporter.take() {
            let _ = reporter.join();
        }
    }
}

fn report_copy(path: &Path) -> io::Result<()> {
    writeln!(io::stderr().lock(), "Page copy saved at {}", path.display())
}

pub(super) fn finish_copies(
    task: scanna::PageCopyTask,
    progress: Option<&Progress>,
) -> anyhow::Result<()> {
    let report = task.finish();
    if let Some(progress) = progress {
        progress.drain();
    } else {
        let paths = match &report {
            Ok(paths) => paths.as_slice(),
            Err(failure) => &failure.committed,
        };
        for path in paths {
            let _ = report_copy(path);
        }
    }
    if let Err(failure) = report {
        if let Some(path) = &failure.destination {
            crate::cli::diagnostic(format_args!("Cannot save page copy at {}", path.display()));
        }
        let error = anyhow::Error::new(failure.reason).context("Page copies stopped");
        crate::cli::diagnostic(format_args!("{error:#}"));
        return Err(error);
    }
    Ok(())
}
