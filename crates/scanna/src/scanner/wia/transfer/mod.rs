mod bitmap;
mod callback;
mod preview_stream;
mod progress;
pub(super) mod settings;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            IWiaPropertyStorage, IWiaTransfer, IWiaTransferCallback, WIA_CATEGORY_FEEDER,
            WIA_ERROR_ITEM_DELETED, WIA_ERROR_PAPER_EMPTY,
        },
        Foundation::{E_ABORT, ERROR_CANCELLED},
    },
    core::{BSTR, Interface},
};

use crate::{
    document::ImportBatch,
    scanner::{Acquisition, ScanPreview, ScanRequest, ScannerError},
};

use self::{callback::Callback, progress::Streams};
use super::{apartment::Apartment, discovery::connect, driver_error, duplex};

pub(in crate::scanner) fn acquire(
    request: ScanRequest,
    cancel: Arc<AtomicBool>,
    preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    if super::legacy::selected(&request.source_id) {
        return super::legacy::acquire(request, cancel, preview);
    }
    let folder = tempfile::tempdir().map_err(ScannerError::TemporaryStorage)?;
    let _apartment = Apartment::initialize()?;
    let root = connect(&request.scanner_id)?;
    let duplex_name = duplex::item_name(&request.source_id);
    let name = duplex_name.as_deref().unwrap_or(&request.source_id);
    // WIA resolves the full item name reported during discovery.
    let item = unsafe { root.FindItemByName(0, &BSTR::from(name)) }.map_err(|error| {
        if error.code() == WIA_ERROR_ITEM_DELETED {
            ScannerError::SourceMissing
        } else {
            driver_error("open the selected scan source")(error)
        }
    })?;
    let category =
        unsafe { item.GetItemCategory() }.map_err(driver_error("read the selected source"))?;
    let props: IWiaPropertyStorage = item.cast().map_err(driver_error("open scan settings"))?;
    let feeder = category == WIA_CATEGORY_FEEDER;
    request.verify_feed(feeder, duplex_name.is_some())?;
    if feeder {
        duplex::select(&props, duplex_name.is_some())?;
    } else if duplex_name.is_some() {
        return Err(ScannerError::SourceMissing);
    }
    settings::apply(&props, &request, feeder)?;
    let transfer: IWiaTransfer = item
        .cast()
        .map_err(driver_error("open the scanner stream"))?;

    let streams = Arc::new(Mutex::new(Streams::new(folder.path().to_path_buf())));
    let callback: IWiaTransferCallback = Callback {
        streams: streams.clone(),
        cancel: cancel.clone(),
        preview: preview.clone(),
    }
    .into();
    // Download calls the Rust callback with an output stream for each acquired image.
    let downloaded = if cancel.load(Ordering::Relaxed) {
        Err(E_ABORT.into())
    } else {
        unsafe { transfer.Download(0, &callback) }
    };
    drop(callback);
    drop(transfer);
    drop(item);

    let (paths, decoded, stopped) = {
        let mut streams = streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let success =
            downloaded.is_ok() && !cancel.load(Ordering::Relaxed) && streams.issue.is_none();
        (
            streams.paths(success),
            std::mem::take(&mut streams.decoded),
            streams.issue.take(),
        )
    };
    let canceled = cancel.load(Ordering::Relaxed)
        || (stopped.is_none()
            && downloaded
                .as_ref()
                .is_err_and(|error| error.code() == ERROR_CANCELLED.to_hresult()));
    let mut issue = match downloaded {
        Err(error) if !canceled && error.code() == WIA_ERROR_PAPER_EMPTY => {
            paths.is_empty().then_some(ScannerError::FeederEmpty)
        }
        Err(error) if !canceled => Some(driver_error("complete the scan")(error)),
        _ => None,
    };
    if issue.is_none() && !canceled && paths.is_empty() {
        issue = Some(ScannerError::EmptyScan);
    }

    let (batch, stopped) = collect(paths, decoded, &preview, stopped);
    Ok(Acquisition {
        batch,
        issue: stopped.or(issue),
        canceled,
    })
}

fn collect(
    paths: Vec<std::path::PathBuf>,
    decoded: Vec<ImportBatch>,
    preview: &ScanPreview,
    mut stopped: Option<ScannerError>,
) -> (ImportBatch, Option<ScannerError>) {
    let mut decoded = decoded.into_iter();
    let mut batch = ImportBatch::default();
    for path in paths {
        if let Some(mut scanned) = decoded.next() {
            batch.pages.append(&mut scanned.pages);
            batch.failures.append(&mut scanned.failures);
        } else {
            // A locked earlier stream can still be complete when the next write fails.
            let first = preview.received(&batch) + batch.failures.len();
            if let Err(error) = read_stream(&path, first, preview, false, &mut batch) {
                stopped = Some(error);
                break;
            }
        }
    }
    (batch, stopped)
}

// A driver can put several sides into one stream. Wait for each handoff before
// checking the next header, including when a locked stream is reopened later.
fn read_stream(
    path: &std::path::Path,
    first: usize,
    preview: &ScanPreview,
    live: bool,
    batch: &mut ImportBatch,
) -> Result<usize, ScannerError> {
    use std::ops::ControlFlow;
    let mut count = 0;
    let result = crate::document::decode::visit(
        path,
        |size| preview.check_size(size),
        |page| {
            let accepted = preview.accept_at(batch, page, first + count, |page| {
                if live {
                    preview.finish_page(|| Some((page.preview(), page.dimensions())));
                }
            });
            if let Err(error) = accepted {
                return ControlFlow::Break(error);
            }
            count += 1;
            ControlFlow::Continue(())
        },
    );
    match result {
        Ok(ControlFlow::Continue(())) => Ok(count),
        Ok(ControlFlow::Break(error)) => Err(error),
        Err(ScannerError::Snapshot(error)) => {
            batch.failures.push((path.to_owned(), error));
            Ok(count)
        }
        Err(error) => Err(error),
    }
}
