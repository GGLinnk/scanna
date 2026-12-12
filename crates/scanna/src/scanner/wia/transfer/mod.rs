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

    let canceled = cancel.load(Ordering::Relaxed)
        || downloaded
            .as_ref()
            .is_err_and(|error| error.code() == ERROR_CANCELLED.to_hresult());
    let paths = streams
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .paths(downloaded.is_ok() && !canceled);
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

    let decoded = std::mem::take(
        &mut streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .decoded,
    );
    let batch = collect(paths, decoded, &preview);
    Ok(Acquisition {
        batch,
        issue,
        canceled,
    })
}

fn collect(
    paths: Vec<std::path::PathBuf>,
    decoded: Vec<ImportBatch>,
    preview: &ScanPreview,
) -> ImportBatch {
    let mut decoded = decoded.into_iter();
    let mut batch = ImportBatch::default();
    for path in paths {
        let mut scanned = decoded.next().unwrap_or_else(|| {
            let mut result = ImportBatch::from_paths(vec![path]);
            let first = batch.pages.len() + batch.failures.len();
            for (offset, page) in result.pages.iter_mut().enumerate() {
                preview.completed(first + offset, page);
            }
            result
        });
        batch.pages.append(&mut scanned.pages);
        batch.failures.append(&mut scanned.failures);
    }
    batch
}
