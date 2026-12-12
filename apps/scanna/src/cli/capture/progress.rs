//! Write physical scan counts without waiting for a terminal inside a driver callback.

use scanna::ScanPreview;
use std::{
    io::{self, Write},
    sync::mpsc,
    thread::{Builder, JoinHandle},
};

pub(in crate::cli) struct Progress {
    sender: mpsc::Sender<Option<[u32; 2]>>,
    reporter: Option<JoinHandle<()>>,
}

impl Progress {
    pub(in crate::cli) fn start() -> io::Result<Self> {
        let (sender, events) = mpsc::channel::<Option<[u32; 2]>>();
        let reporter = Builder::new()
            .name("scanna-progress".into())
            .spawn(move || {
                for (index, [width, height]) in
                    events.into_iter().map_while(|event| event).enumerate()
                {
                    let number = index + 1;
                    if writeln!(
                        io::stderr().lock(),
                        "Received side {number} ({width} x {height} px)."
                    )
                    .is_err()
                    {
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
            let _ = sender.send(Some(page.dimensions()));
        })
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        // Finish queued messages after export, even if a driver still retains a callback.
        let _ = self.sender.send(None);
        if let Some(reporter) = self.reporter.take() {
            let _ = reporter.join();
        }
    }
}

pub(super) fn finish_copies(task: scanna::PageCopyTask) -> anyhow::Result<()> {
    let report = task.finish();
    let paths = match &report {
        Ok(paths) => paths.as_slice(),
        Err(failure) => &failure.committed,
    };
    for path in paths {
        crate::cli::diagnostic(format_args!("Page copy saved at {}", path.display()));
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
