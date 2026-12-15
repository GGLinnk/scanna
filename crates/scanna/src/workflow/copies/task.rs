//! Bound image work to one queued physical side while the scanner runs.

use super::PageCopies;
use crate::{BatchFailure, DocumentError, Page, ScanPreview, ScanProfile};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, SyncSender},
    },
    thread::{Builder, JoinHandle},
};

type Report = Result<Vec<PathBuf>, BatchFailure>;

/// The image writer for one transfer, independent of the final document.
///
/// Keep this handle until acquisition returns, then collect the result
/// outside the interface thread with [Self::finish].
#[must_use = "Finish the writer after acquisition to collect paths and errors"]
pub struct PageCopyTask {
    sender: Arc<SyncSender<Page>>,
    worker: JoinHandle<Report>,
}

impl PageCopyTask {
    pub(super) fn start(
        copies: PageCopies,
        profile: ScanProfile,
        preview: ScanPreview,
    ) -> io::Result<(ScanPreview, Self)> {
        let (send, input) = mpsc::sync_channel(1);
        let sender = Arc::new(send);
        // A driver retaining the callback cannot keep the writer waiting after completion.
        let producer = Arc::downgrade(&sender);
        let preview = preview.observe(move |page| {
            if let Some(sender) = producer.upgrade() {
                let _ = sender.send(page.clone());
            }
        });
        let worker = Builder::new()
            .name("scanna-page-copies".into())
            .spawn(move || {
                let mut committed = Vec::new();
                let mut destination = None;
                let result = (|| {
                    let append = profile.prepare_processing()?;
                    for source in input {
                        let mut pages = Vec::new();
                        let processed = append(source, &mut pages);
                        for page in pages {
                            destination = Some(copies.directory.clone());
                            let path = copies.destination()?;
                            destination = Some(path.clone());
                            let saved = copies.write(page, &profile, &path)?;
                            destination = None;
                            let saved = committed.push_mut(saved);
                            if let Some(notify) = &copies.published {
                                catch_unwind(AssertUnwindSafe(|| notify(saved)))
                                    .map_err(|_| DocumentError::PageCopyObserver)?;
                            }
                        }
                        // A later region can fail after earlier regions were completed.
                        processed?;
                    }
                    Ok(())
                })();
                match result {
                    Ok(()) => Ok(committed),
                    Err(reason) => Err(BatchFailure {
                        committed: committed.into(),
                        destination,
                        reason,
                    }),
                }
            })?;
        Ok((preview, Self { sender, worker }))
    }

    /// Waits for completed sides and returns this transfer's committed paths in order.
    ///
    /// # Errors
    ///
    /// Returns earlier paths and the first processing or publication error.
    /// An observer panic includes the file it just received in the committed paths.
    /// A worker panic outside the observer is reported as an interrupted write.
    pub fn finish(self) -> Report {
        drop(self.sender);
        self.worker.join().unwrap_or_else(|_| {
            Err(BatchFailure {
                committed: Arc::default(),
                destination: None,
                reason: DocumentError::Write(io::Error::other(
                    "Page copy worker stopped unexpectedly",
                )),
            })
        })
    }
}
