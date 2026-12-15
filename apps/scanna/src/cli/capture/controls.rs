use super::{
    Interrupted,
    defaults::{CANCEL_POLL, MAX_CONTROL_BYTES},
};
use anyhow::Result;
use scanna::{CaptureGroup, GroupName, ScanSeries};
use std::{
    io::{self, BufRead, Read},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    time::Instant,
};

#[derive(Default)]
pub(super) struct Controls {
    input: Option<Receiver<io::Result<String>>>,
    closed: bool,
    group_controls: bool,
}

impl Controls {
    pub(super) fn new(group_controls: bool) -> Self {
        Self {
            group_controls,
            ..Default::default()
        }
    }

    fn change_group(&self, session: &mut ScanSeries, command: &str) -> bool {
        if !self.group_controls {
            return false;
        }
        let group = if command.eq_ignore_ascii_case("ungroup") {
            CaptureGroup::Ungrouped
        } else if command.eq_ignore_ascii_case("source") {
            CaptureGroup::FromSource
        } else if let Some((action, name)) = command.split_once(char::is_whitespace)
            && action.eq_ignore_ascii_case("group")
            && let Some(group) = GroupName::new(name)
        {
            CaptureGroup::Named(group)
        } else {
            return false;
        };
        session.pause(Instant::now());
        session.set_capture_group(group);
        crate::cli::diagnostic(match group {
            CaptureGroup::Named(_) => "Group set for future scans.",
            CaptureGroup::Ungrouped => "Future scans will be ungrouped.",
            CaptureGroup::FromSource => "Future scans will keep the source groups.",
        });
        if session.paused() {
            crate::cli::diagnostic("Paused. Enter scans once. Type r to resume or q to finish.");
        }
        true
    }

    // One bounded reader keeps cancellation responsive even when the terminal is idle.
    fn open(&mut self) -> io::Result<()> {
        let (sender, receiver) = mpsc::sync_channel(0);
        std::thread::Builder::new()
            .name("scanna-stdin".into())
            .spawn(move || {
                let mut input = io::stdin().lock();
                loop {
                    let mut line = String::new();
                    let result = match input
                        .by_ref()
                        .take(MAX_CONTROL_BYTES + 1)
                        .read_line(&mut line)
                    {
                        Ok(0) => break,
                        Ok(n) if n as u64 > MAX_CONTROL_BYTES => Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Series command is too long",
                        )),
                        Ok(_) => Ok(line),
                        Err(error) => Err(error),
                    };
                    let done = result.as_ref().is_err()
                        || result
                            .as_ref()
                            .is_ok_and(|s| s.trim().eq_ignore_ascii_case("q"));
                    if sender.send(result).is_err() || done {
                        break;
                    }
                }
            })?;
        self.input = Some(receiver);
        Ok(())
    }

    pub(super) fn advance(
        &mut self,
        session: &mut ScanSeries,
        cancel: &AtomicBool,
    ) -> Result<bool> {
        session.schedule_next(Instant::now());
        if self.input.is_none() && !self.closed {
            self.open()?;
        }
        let timed = session.remaining(Instant::now()).is_some();
        if !self.closed {
            if self.group_controls {
                crate::cli::diagnostic(if timed {
                    "Pause with p before typing group NAME, ungroup or source for future scans."
                } else {
                    "Type group NAME, ungroup or source for future scans."
                });
            }
            if timed {
                crate::cli::diagnostic(
                    "Enter scans once. Type p to pause, r to resume or q to finish.",
                );
            } else {
                crate::cli::diagnostic(
                    "Replace the page and press Enter to scan, or type q to finish.",
                );
            }
        }
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Interrupted.into());
            }
            let remaining = session
                .remaining(Instant::now())
                .filter(|_| !session.paused());
            let delay = remaining.unwrap_or(CANCEL_POLL).min(CANCEL_POLL);
            let Some(input) = &self.input else {
                // A finite timed job and unattended feeder polling can run without stdin.
                if remaining.is_none()
                    || (session.batches().is_none() && session.capture_limit().is_none())
                {
                    return Ok(false);
                }
                if delay.is_zero() {
                    return Ok(true);
                }
                std::thread::sleep(delay);
                continue;
            };
            let line = match input.recv_timeout(delay) {
                Ok(line) => line?,
                Err(RecvTimeoutError::Disconnected) => {
                    self.input = None;
                    self.closed = true;
                    continue;
                }
                Err(RecvTimeoutError::Timeout) if delay.is_zero() => return Ok(true),
                Err(RecvTimeoutError::Timeout) => continue,
            };
            let command = line.trim();
            if line.trim_end_matches(['\r', '\n']).is_empty() {
                return Ok(true);
            }
            if command.eq_ignore_ascii_case("q") {
                return Ok(false);
            }
            if self.change_group(session, command) {
                continue;
            }
            if timed && command.eq_ignore_ascii_case("p") {
                session.pause(Instant::now());
                crate::cli::diagnostic(
                    "Paused. Enter scans once. Type r to resume or q to finish.",
                );
            } else if timed && command.eq_ignore_ascii_case("r") {
                session.resume(Instant::now());
                crate::cli::diagnostic("Timer running.");
            } else {
                crate::cli::diagnostic(
                    "Unknown series command. Press Enter to scan or type q to finish.",
                );
            }
        }
    }
}
