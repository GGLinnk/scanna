mod band;
mod browser;
mod delegate;
mod main_thread;
mod raster;
pub(super) mod run_loop;
mod session;
mod transfer;
mod unit;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::scanner::{Acquisition, ScanPreview, ScanRequest, Scanner, ScannerError, Source};

use self::{browser::Browser, session::Session};

pub(super) fn discover() -> Result<Vec<Scanner>, ScannerError> {
    let browser = Browser::start();
    Ok(browser.enumerate())
}

pub(super) fn sources(scanner: &Scanner) -> Result<Vec<Source>, ScannerError> {
    let browser = Browser::start();
    let session = Session::open(browser.find(&scanner.id)?)?;
    let mut sources = Vec::new();
    for kind in session.source_types()? {
        let unit = session.select(kind)?;
        sources.extend(unit.with(|unit| unit::describe(unit, kind))?);
    }
    Ok(sources)
}

pub(super) fn acquire(
    request: ScanRequest,
    cancel: &AtomicBool,
    preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    let (kind, duplex) = unit::parse_source_id(&request.source_id)?;
    let temporary = tempfile::tempdir().map_err(ScannerError::TemporaryStorage)?;
    let directory = temporary
        .path()
        .canonicalize()
        .map_err(ScannerError::TemporaryStorage)?;
    let browser = Browser::start();
    let session = Session::open(browser.find(&request.scanner_id)?)?;
    if !session.source_types()?.contains(&kind) {
        return Err(ScannerError::SourceMissing);
    }
    let unit = session.select(kind)?;
    let use_bands = unit.with(|unit| {
        unit::configure(unit, kind, duplex, &request)?;
        Ok::<_, ScannerError>(unit::supports_bands(unit, kind))
    })?;
    let mut transfer = transfer::Transfer::new(&directory, preview, use_bands, request.page_limit);
    let issue = session.scan(&mut transfer, cancel);
    Ok(transfer.finish(issue, cancel.load(Ordering::Relaxed)))
}
