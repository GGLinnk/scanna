mod defaults;
mod job;
mod outcome;
mod packets;
pub(in crate::scanner) mod query;

use super::{Acquisition, ImportBatch, SanePageLimit, ScanPreview, ScanRequest, ScannerError};
use crate::document::program;
use defaults::{ACCEPTED, INPUT, OUTCOME, REQUEST_BYTES};
use outcome::Outcome;
use std::{
    io::{self, BufRead, Read},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    time::Duration,
};

static WORKER: OnceLock<SaneWorker> = OnceLock::new();

pub(super) fn configured() -> Option<&'static SaneWorker> {
    WORKER.get()
}

// A closed pipe also stops the job when the parent exits unexpectedly.
fn read_receipts(mut input: impl Read, accepted: SyncSender<()>, cancel: &AtomicBool) {
    let mut command = [0];
    while input.read_exact(&mut command).is_ok() && command == [ACCEPTED] {
        if accepted.send(()).is_err() {
            return;
        }
    }
    cancel.store(true, Ordering::Release);
}

/// Isolates SANE calls in a matching local Scanna executable.
///
/// Choose [Self::enable_with_queries] to isolate read-only lookups and transfers.
/// Use [Self::enable] for transfers alone.
/// Without registration the library calls SANE directly.
/// Explicit maintenance commands always run in the caller.
pub struct SaneWorker {
    executable: PathBuf,
    idle: Duration,
    queries: bool,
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
        Self::register(executable, idle, false)
    }

    /// Isolates discovery, source queries, maintenance listings and scan transfers.
    ///
    /// The matching executable must route [Self::COMMAND] to [Self::serve].
    /// [crate::DriverTimeouts::query] limits each lookup independently of the transfer idle time.
    /// A zero query limit disables the deadline for receiving the result.
    /// After closing the device, the worker can spend up to two seconds unloading SANE.
    /// An expired lookup never starts a scan or retries a device operation.
    ///
    /// # Errors
    ///
    /// The executable must be an existing absolute file and registration must be unique.
    pub fn enable_with_queries(executable: &Path, idle: Duration) -> Result<(), ScannerError> {
        Self::register(executable, idle, true)
    }

    fn register(executable: &Path, idle: Duration, queries: bool) -> Result<(), ScannerError> {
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
                queries,
            })
            .map_err(|_| ScannerError::Busy)
    }

    /// Serves one private query or transfer in the job directory.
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
        // A transfer starts with a JSON array. Only tagged objects describe lookups.
        if line.trim_start().starts_with('{') {
            return query::serve(&line);
        }
        let (request, limit, (limits, page, collect)): (
            ScanRequest,
            SanePageLimit,
            (crate::ScanLimits, crate::PageLimits, bool),
        ) = serde_json::from_str(&line).map_err(|_| ScannerError::Interrupted)?;
        if !request.valid_limit() {
            return Err(ScannerError::PageLimit);
        }
        if request.area.is_some_and(|area| !area.valid()) {
            return Err(ScannerError::Area);
        }

        let cancel = Arc::<AtomicBool>::default();
        let signal = Arc::clone(&cancel);
        let (accepted, receipts) = mpsc::sync_channel(0);
        std::thread::Builder::new()
            .name("scanna-sane-control".into())
            .spawn(move || read_receipts(io::stdin(), accepted, &signal))
            .map_err(ScannerError::Start)?;
        let mut preview = ScanPreview::new(|frame| {
            // Losing a preview must not discard a completed scan.
            let _ = packets::send_frame(frame);
        })
        .on_input(packets::input_notifier(PathBuf::from(INPUT)));
        // The worker has no access to the parent process's retained count.
        preview.tracking = Some(crate::scanner::acquisition::limits::Tracking::new(
            limits, page, collect,
        ));
        let mut index = 0;
        // Close the device before publishing. A driver may then hang unloading its libraries.
        let api = super::Api::load();
        let result = match api {
            Ok(ref api) => {
                super::transfer(api, &request, limit, &cancel, &preview, |image, dpi| {
                    page.check_pixels([image.width(), image.height()])?;
                    preview.record_decoded(image.as_bytes().len() as u64)?;
                    let packet = PathBuf::from(packets::page_name(index));
                    packets::send_page(&packet, image, dpi)?;
                    index += 1;
                    // Wait for delivery, including the callback, without inspecting a
                    // packet that the parent may be deleting at the same time.
                    if receipts.recv().is_err() && !cancel.load(Ordering::Acquire) {
                        return Err(ScannerError::Interrupted);
                    }
                    Ok(())
                })
            }
            Err(error) => Err(error),
        };
        Outcome::from_transfer(result).publish(Path::new(OUTCOME), index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_receipt_releases_one_side_and_pipe_closure_stops_the_driver() {
        for commands in [&[ACCEPTED, ACCEPTED][..], &[ACCEPTED], &[]] {
            let cancel = AtomicBool::new(false);
            let (send, receive) = mpsc::sync_channel(0);
            std::thread::scope(|scope| {
                scope.spawn(|| read_receipts(commands, send, &cancel));
                for _ in commands {
                    receive.recv_timeout(defaults::STOP_GRACE).unwrap();
                }
                assert_eq!(
                    receive.recv_timeout(defaults::STOP_GRACE),
                    Err(mpsc::RecvTimeoutError::Disconnected)
                );
                assert!(cancel.load(Ordering::Acquire));
            });
        }
    }
}
