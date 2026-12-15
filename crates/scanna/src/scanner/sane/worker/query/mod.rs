//! Read SANE capabilities without holding a blocked driver in the desktop or CLI.

mod reply;
#[cfg(test)]
mod tests;

use super::{
    SaneWorker, configured,
    defaults::{POLL, QUERY_REPLY, STOP_GRACE},
    job::Job,
};
use crate::scanner::{
    DriverTimeouts, Maintenance, Scanner, ScannerError, Source,
    acquisition::Reservation,
    driver,
    sane::{self, Api, api},
};
use reply::Reply;
use std::{
    io::{self, Seek, Write},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "query", content = "device", deny_unknown_fields)]
enum Query {
    Devices,
    Sources(String),
    Maintenance(String),
}

pub(in crate::scanner) fn discover() -> Result<Vec<Scanner>, ScannerError> {
    match Query::Devices.run(None)? {
        Reply::Devices(devices) => Ok(devices),
        _ => Err(ScannerError::Interrupted),
    }
}

pub(in crate::scanner) fn sources(
    scanner: &Scanner,
    id: &str,
) -> Result<Vec<Source>, ScannerError> {
    // The parent reserves the full device ID, including the platform prefix.
    let reservation = Reservation::claim(&scanner.id)?;
    match Query::Sources(id.to_owned()).run(Some(reservation))? {
        Reply::Sources(sources) => Ok(sources),
        _ => Err(ScannerError::Interrupted),
    }
}

pub(in crate::scanner) fn list_maintenance(
    reservation: Reservation,
    id: &str,
) -> Result<Vec<Maintenance>, ScannerError> {
    match Query::Maintenance(id.to_owned()).run(Some(reservation))? {
        Reply::Maintenance(actions) => Ok(actions),
        _ => Err(ScannerError::Interrupted),
    }
}

impl Query {
    fn parse(request: &str) -> Result<Self, ScannerError> {
        serde_json::from_str(request).map_err(|_| ScannerError::Interrupted)
    }

    fn action(&self) -> &'static str {
        match self {
            Self::Devices => "list SANE scanners",
            Self::Sources(_) => "read the scan sources",
            Self::Maintenance(_) => "list scanner maintenance actions",
        }
    }

    fn read(&self, api: &Api) -> Result<Reply, ScannerError> {
        match self {
            Self::Devices => sane::read_devices(api).map(Reply::Devices),
            Self::Sources(id) => sane::read_sources(api, id).map(Reply::Sources),
            Self::Maintenance(id) => {
                sane::options::maintenance(api, id, None, None).map(Reply::Maintenance)
            }
        }
    }

    fn run(self, reservation: Option<Reservation>) -> Result<Reply, ScannerError> {
        let worker = configured().filter(|worker| worker.queries);
        let cleanup = if worker.is_some() {
            STOP_GRACE + POLL
        } else {
            Duration::ZERO
        };
        driver::query_with_cleanup(
            self.action(),
            DriverTimeouts::current().query,
            cleanup,
            move |deadline| {
                let _reservation = reservation;
                if let Some(worker) = worker {
                    let _session = api::claim()?;
                    let mut job = self.start(worker, deadline)?;
                    self.receive(&mut job, deadline)
                } else {
                    self.read(&Api::load()?)
                }
            },
        )
    }

    fn start(&self, worker: &SaneWorker, deadline: Option<Instant>) -> Result<Job, ScannerError> {
        // A worker that stalls at startup cannot block a write to its input pipe.
        let input = self.input().map_err(ScannerError::Start)?;
        if deadline.is_some_and(|end| Instant::now() >= end) {
            return Err(self.timeout());
        }
        Job::spawn(worker, "scanna-query-", input.into()).map_err(ScannerError::Start)
    }

    fn input(&self) -> io::Result<std::fs::File> {
        let mut file = tempfile::tempfile()?;
        file.write_all(&Job::request(self)?)?;
        file.rewind()?;
        Ok(file)
    }

    fn timeout(&self) -> ScannerError {
        ScannerError::SaneQueryTimeout {
            action: self.action(),
        }
    }

    fn receive(&self, job: &mut Job, deadline: Option<Instant>) -> Result<Reply, ScannerError> {
        let path = job.directory.path().join(QUERY_REPLY);
        loop {
            if let Some(status) = job.child.try_wait().map_err(ScannerError::Start)? {
                if !status.success() {
                    return Err(ScannerError::Interrupted);
                }
                break;
            }
            if path.try_exists().map_err(ScannerError::Start)? {
                job.wait_for_unload()?;
                break;
            }
            let delay = deadline.map_or(POLL, |end| {
                POLL.min(end.saturating_duration_since(Instant::now()))
            });
            if delay.is_zero() {
                job.child.kill().map_err(ScannerError::Start)?;
                job.child.wait().map_err(ScannerError::Start)?;
                return Err(self.timeout());
            }
            std::thread::sleep(delay);
        }
        Reply::read(&path, self)
    }
}

pub(super) fn serve(request: &str) -> Result<(), ScannerError> {
    let query = Query::parse(request)?;
    // Close the device first. Keep the library loaded until the result is durable.
    let api = Api::load();
    let result = match api {
        Ok(ref api) => query.read(api),
        Err(error) => Err(error),
    };
    Reply::publish(std::path::Path::new(QUERY_REPLY), &query, result)
}
