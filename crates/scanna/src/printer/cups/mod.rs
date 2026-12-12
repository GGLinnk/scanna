mod api;
mod destinations;
mod options;
mod state;

use std::{ffi::CString, os::unix::ffi::OsStrExt};

use crate::printer::{Orientation, PrintQueue, PrintRequest, PrinterError};

use self::{api::Api, destinations::Destinations, options::Options};

pub(in crate::printer) fn discover() -> Result<Vec<PrintQueue>, PrinterError> {
    let api = Api::load()?;
    Ok(Destinations::read(&api)?.printers())
}

pub(in crate::printer) fn submit(request: &PrintRequest) -> Result<i32, PrinterError> {
    let api = Api::load()?;
    let queue = Destinations::read(&api)?
        .printers()
        .into_iter()
        .find(|queue| queue.printer.name == request.printer)
        .ok_or_else(|| PrinterError::Cups {
            action: "open the selected printer",
            reason: "The queue is no longer available. Refresh the printer list.".into(),
        })?;
    if queue.state.rejects_jobs() {
        return Err(PrinterError::Cups {
            action: "submit the print job",
            reason: "The queue is not accepting jobs.".into(),
        });
    }
    let folder = tempfile::tempdir().map_err(PrinterError::PrintFile)?;
    let path = folder.path().join("Scanna.pdf");
    request
        .preview()
        .map_err(|_| PrinterError::EmptyDocument)?
        .write_pdf(&path, None)?;
    let destination = CString::new(request.printer.as_str())
        .map_err(|error| invalid("read the printer name", error))?;
    let path = CString::new(path.as_os_str().as_bytes())
        .map_err(|error| invalid("read the print spool path", error))?;
    let mut options = Options::new(&api);
    options.add(
        c"copies",
        &CString::new(request.copies.max(1).to_string()).expect("decimal copies contain no NUL"),
    )?;
    options.add(c"print-scaling", c"fit")?;
    match request.orientation {
        Orientation::PrinterDefault => {}
        Orientation::Portrait => options.add(c"orientation-requested", c"3")?,
        Orientation::Landscape => options.add(c"orientation-requested", c"4")?,
    }
    // CUPS consumes the local PDF synchronously and returns the queued job ID.
    let job = unsafe {
        (api.print_file)(
            destination.as_ptr(),
            path.as_ptr(),
            c"Scanna document".as_ptr(),
            options.count,
            options.ptr,
        )
    };
    if job <= 0 {
        return Err(api.error("submit the print job"));
    }
    Ok(job)
}

fn invalid(action: &'static str, error: impl std::fmt::Display) -> PrinterError {
    PrinterError::Cups {
        action,
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn print_service_thread_state_can_be_released_after_discovery() {
        // Queue availability is optional. Exiting a worker must always be safe.
        for _ in 0..2 {
            std::thread::spawn(|| {
                let _ = super::discover();
            })
            .join()
            .unwrap();
        }
    }
}
