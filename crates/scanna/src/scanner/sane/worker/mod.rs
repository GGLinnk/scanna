mod defaults;
mod job;
mod outcome;
mod packets;

use super::{Acquisition, ImportBatch, SanePageLimit, ScanPreview, ScanRequest, ScannerError};
use crate::document::program;
use defaults::{INPUT, OUTCOME, REQUEST_BYTES};
use outcome::Outcome;
use std::{
    io::{self, BufRead, Read},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

static WORKER: OnceLock<SaneWorker> = OnceLock::new();

pub(super) fn configured() -> Option<&'static SaneWorker> {
    WORKER.get()
}

/// Runs each SANE transfer in its own local process.
///
/// Register the matching application at startup to isolate blocked driver calls.
/// Discovery and maintenance stay in the caller.
/// Without registration the library talks to SANE directly.
pub struct SaneWorker {
    executable: PathBuf,
    idle: Duration,
}

impl SaneWorker {
    /// Private command handled by the matching Scanna executable.
    pub const COMMAND: &str = defaults::COMMAND;

    /// Default time without scan data, a preview or a completed page.
    pub const DEFAULT_IDLE_SECONDS: u64 = crate::scanner::DriverTimeouts::DEFAULT_IDLE_SECONDS;

    /// Registers the executable once for all SANE transfers in this process.
    ///
    /// Nonempty reads count as progress even before the first complete row.
    /// Inactivity reports [ScannerError::DriverIdle] and retains completed pages.
    /// Pass a zero duration to wait indefinitely until the caller requests cancellation.
    ///
    /// # Errors
    ///
    /// The executable must be an existing absolute file and registration must be unique.
    pub fn enable(executable: &Path, idle: Duration) -> Result<(), ScannerError> {
        if !program::valid(executable) || !executable.is_file() {
            return Err(ScannerError::Start(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Choose an absolute Scanna executable",
            )));
        }
        WORKER
            .set(Self {
                executable: executable.to_owned(),
                idle,
            })
            .map_err(|_| ScannerError::Busy)
    }

    /// Serves one private transfer in the job directory and returns to the application entry point.
    ///
    /// The parent owns the input pipe, completed pages and cleanup of the job directory.
    /// The child must exit after this call.
    ///
    /// # Errors
    ///
    /// Invalid requests and unavailable storage stop the child before a result is published.
    pub fn serve() -> Result<(), ScannerError> {
        let mut line = String::new();
        io::stdin()
            .lock()
            .take(REQUEST_BYTES)
            .read_line(&mut line)
            .map_err(ScannerError::Start)?;
        if !line.ends_with('\n') {
            return Err(ScannerError::Interrupted);
        }
        let (request, limit, (limits, collect)): (
            ScanRequest,
            SanePageLimit,
            (crate::ScanLimits, bool),
        ) = serde_json::from_str(&line).map_err(|_| ScannerError::Interrupted)?;
        if !request.valid_limit() {
            return Err(ScannerError::PageLimit);
        }
        if request.area.is_some_and(|area| !area.valid()) {
            return Err(ScannerError::Area);
        }

        let cancel = Arc::<AtomicBool>::default();
        let signal = Arc::clone(&cancel);
        std::thread::Builder::new()
            .name("scanna-sane-stop".into())
            .spawn(move || {
                // Closing the parent's end also covers an unexpected parent exit.
                let _ = io::stdin().read(&mut [0]);
                signal.store(true, Ordering::Relaxed);
            })
            .map_err(ScannerError::Start)?;
        let mut preview = ScanPreview::new(|frame| {
            // Losing a preview must not discard a completed scan.
            let _ = packets::send_frame(frame);
        })
        .on_input(packets::input_notifier(PathBuf::from(INPUT)));
        // The worker has no access to the parent process's retained count.
        preview.tracking = Some(crate::scanner::acquisition::limits::Tracking::new(
            limits, collect,
        ));
        let mut index = 0;
        // Close the device before publishing. A driver may then hang unloading its libraries.
        let api = super::Api::load();
        let result = match api {
            Ok(ref api) => {
                super::transfer(api, &request, limit, &cancel, &preview, |image, dpi| {
                    preview.record_decoded(image.as_bytes().len() as u64)?;
                    let packet = PathBuf::from(packets::page_name(index));
                    packets::send_page(&packet, image, dpi)?;
                    index += 1;
                    // The parent removes a packet after accepting it, including any page callback.
                    while !cancel.load(Ordering::Relaxed)
                        && packet.try_exists().map_err(ScannerError::Start)?
                    {
                        std::thread::sleep(defaults::POLL);
                    }
                    Ok(())
                })
            }
            Err(error) => Err(error),
        };
        Outcome::from_transfer(result).publish(Path::new(OUTCOME), index)
    }
}
