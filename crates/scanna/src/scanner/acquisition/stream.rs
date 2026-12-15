//! Transfer one owned page at a time to the calling thread.

use super::{ScanHandle, ScanPreview, ScanRequest, ScannerError};
use crate::{Acquisition, DocumentError, Page};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver, SyncSender},
    },
};

/// Final status after the caller has taken ownership of each completed page.
#[derive(Debug)]
pub struct StreamedAcquisition {
    /// Number of successfully decoded pages passed to the consumer.
    pub delivered: usize,
    /// Individual input failures in source order.
    pub failures: Vec<(PathBuf, DocumentError)>,
    /// Transfer failure after delivery began or a driver-reported acquisition error.
    pub issue: Option<ScannerError>,
    /// Whether cancellation stopped the transfer.
    pub canceled: bool,
}

/// Gives the caller each finished page in order without collecting the batch.
///
/// The callback receives a one-based number and an owned [Page] on the calling thread.
/// The borrowed [ScanPreview::on_page] observer runs first on the transfer side.
/// The next handoff waits until the callback returns.
/// [crate::ScanLimits] counts every side and checks each decoded page separately.
/// Use [ScanPreview::count_streamed_pages] to count the full decoded batch as well.
/// Set the cancellation flag to stop, and keep the pages already received.
/// A driver may still supply a side it finished before cancellation.
/// On macOS keep the main event loop running when calling from a background thread.
///
/// # Errors
///
/// Setup failures return [ScannerError].
/// Inspect [StreamedAcquisition::issue] and [StreamedAcquisition::failures] for partial results.
/// A callback panic requests cancellation and reports [ScannerError::Interrupted].
///
/// # Examples
///
/// ```
/// use scanna::{ScanPreview, Scanner, scanner};
/// use std::sync::Arc;
///
/// let device = Scanner::sample();
/// let feeder = scanner::sources(&device)?.into_iter().find(|source| source.feeder).unwrap();
/// let request = feeder.request(&device, feeder.defaults(), false).unwrap();
/// let mut sizes = Vec::new();
/// let report = scanner::acquire_with_pages(request, Arc::default(), ScanPreview::new(|_| {}),
///     |number, page| {
///         assert_eq!(number, sizes.len() + 1);
///         sizes.push(page.dimensions());
///     })?;
/// assert!(report.issue.is_none() && report.failures.is_empty());
/// assert_eq!(report.delivered, sizes.len());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn acquire_with_pages(
    request: ScanRequest,
    cancel: Arc<AtomicBool>,
    preview: ScanPreview,
    on_page: impl FnMut(usize, Page),
) -> Result<StreamedAcquisition, ScannerError> {
    stream(cancel, preview, on_page, move |stop, events| {
        crate::scanner::acquire(request, stop, events)
    })
}

type Handoff = (Page, SyncSender<()>);

pub(crate) fn stream(
    cancel: Arc<AtomicBool>,
    preview: ScanPreview,
    mut on_page: impl FnMut(usize, Page),
    transfer: impl FnOnce(Arc<AtomicBool>, ScanPreview) -> Result<Acquisition, ScannerError>
    + Send
    + 'static,
) -> Result<StreamedAcquisition, ScannerError> {
    let observer = ScanHandle::controller(Arc::clone(&cancel));
    let events = preview.guarded(observer.clone());
    let (sender, pages) = mpsc::sync_channel::<Handoff>(0);
    let worker = std::thread::Builder::new()
        .name("scanna-page-stream".into())
        .spawn(move || {
            // A retained driver callback must not keep the receiving loop alive.
            let lifetime = Arc::new(sender);
            let output = Arc::downgrade(&lifetime);
            let events = events.into_pages(Arc::default(), move |page| {
                if let Some(output) = output.upgrade() {
                    let (finished, wait) = mpsc::sync_channel(0);
                    if output.send((page, finished)).is_ok() {
                        let _ = wait.recv();
                    }
                }
            });
            transfer(cancel, events)
        })
        .map_err(ScannerError::Start)?;

    let mut delivered = 0;
    let mut failed = false;
    while let Some((page, finished)) = receive(&pages) {
        if !failed {
            delivered += 1;
            if !ScanHandle::call(|| on_page(delivered, page)) {
                failed = true;
                observer.cancel();
            }
        }
        // Release the transfer even if the consumer unwound.
        drop(finished);
    }

    let report = match worker.join() {
        Ok(report) if !failed && !observer.interrupted() => report,
        _ => Err(ScannerError::Interrupted),
    };
    match report {
        Ok(report) => {
            debug_assert!(report.batch.pages.is_empty());
            Ok(StreamedAcquisition {
                delivered,
                failures: report.batch.failures,
                issue: report.issue,
                canceled: report.canceled,
            })
        }
        Err(error) if delivered == 0 => Err(error),
        Err(error) => Ok(StreamedAcquisition {
            delivered,
            failures: Vec::new(),
            issue: Some(error),
            canceled: observer.cancellation_requested(),
        }),
    }
}

fn receive(pages: &Receiver<Handoff>) -> Option<Handoff> {
    #[cfg(target_os = "macos")]
    if objc2::MainThreadMarker::new().is_some() {
        loop {
            match pages.try_recv() {
                Ok(page) => return Some(page),
                Err(mpsc::TryRecvError::Disconnected) => return None,
                Err(mpsc::TryRecvError::Empty) => crate::scanner::image_capture::run_loop::tick(),
            }
        }
    }
    pages.recv().ok()
}
