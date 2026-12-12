use super::{
    NetworkError, agent, capabilities,
    defaults::{CANCEL_POLL, MAX_PAGE_BYTES},
    retry::PageWait,
};
use crate::{Acquisition, ImportBatch, ScanPreview, ScanRequest, ScannerError};
use std::ops::ControlFlow;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use url::Url;

fn job_url(base: &str, location: &str) -> Result<Url, NetworkError> {
    let jobs = Url::parse(&format!("{base}/ScanJobs/"))?;
    let job = jobs.join(location)?;
    let segment = job
        .path()
        .strip_prefix(jobs.path())
        .unwrap_or_default()
        .trim_end_matches('/');
    if job.origin() != jobs.origin()
        || segment.is_empty()
        || segment.contains('/')
        || !job.username().is_empty()
        || job.password().is_some()
        || job.fragment().is_some()
        || job.query().is_some()
    {
        return Err(NetworkError::Job);
    }
    Ok(job)
}

fn release(client: &ureq::Agent, job: &str) -> Result<(), NetworkError> {
    let response = client
        .delete(job)
        .config()
        .timeout_global(Some(super::CONNECT_TIMEOUT))
        .build()
        .call()?;
    if response.status().is_success() || matches!(response.status().as_u16(), 404 | 410) {
        Ok(())
    } else {
        Err(NetworkError::Status(response.status().as_u16()))
    }
}

// One worker owns DELETE. Cancellation can then reach the scanner while a
// NextDocument request is still blocked waiting for the device to send data.
fn with_job(
    client: &ureq::Agent,
    job: &str,
    cancel: &AtomicBool,
    receive: impl FnOnce() -> Result<(), NetworkError>,
) -> Result<(), NetworkError> {
    std::thread::scope(|scope| {
        let (finished, listen) = mpsc::channel::<()>();
        let worker = std::thread::Builder::new()
            .name("scanna-airscan-release".into())
            .spawn_scoped(scope, move || {
                while !cancel.load(Ordering::Relaxed)
                    && matches!(
                        listen.recv_timeout(CANCEL_POLL),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
                {}
                release(client, job)
            });
        let Ok(worker) = worker else {
            release(client, job)?;
            return Err(NetworkError::Supervision);
        };
        let result = receive();
        drop(finished);
        let cleanup = worker.join().map_err(|_| NetworkError::Supervision)?;
        if cancel.load(Ordering::Relaxed) {
            // A successful cancellation may close the pending HTTP connection.
            cleanup
        } else {
            result.and(cleanup)
        }
    })
}

pub(in crate::scanner) fn acquire(
    base: &str,
    request: &ScanRequest,
    cancel: &AtomicBool,
    preview: &ScanPreview,
) -> Result<Acquisition, ScannerError> {
    let mut result = Acquisition {
        batch: ImportBatch::default(),
        issue: None,
        canceled: cancel.load(Ordering::Relaxed),
    };
    if result.canceled {
        return Ok(result);
    }
    let client = agent(base)?;
    let input = capabilities(&client, base)?
        .into_iter()
        .find(|c| {
            super::matches(
                &c.source,
                &request.source_id,
                request.resolution,
                request.color,
            )
        })
        .ok_or(ScannerError::SourceMissing)?;
    request.verify_feed(input.source.feeder, input.source.duplex)?;
    let settings = input.settings(request)?;
    if cancel.load(Ordering::Relaxed) {
        result.canceled = true;
        return Ok(result);
    }
    let created = client
        .post(format!("{base}/ScanJobs"))
        .header("Content-Type", "text/xml; charset=utf-8")
        .send(settings.as_bytes())
        .map_err(NetworkError::from)?;
    if !created.status().is_success() {
        return Err(NetworkError::Status(created.status().as_u16()).into());
    }
    let location = created
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .ok_or(NetworkError::Job)?;
    let url = job_url(base, location)?;
    let job = url.as_str().trim_end_matches('/');
    let next = format!("{job}/NextDocument");
    let transfer = with_job(&client, job, cancel, || {
        let mut wait = PageWait::new();
        while !cancel.load(Ordering::Relaxed) {
            let mut response = client
                .get(&next)
                .config()
                .timeout_recv_response(Some(wait.remaining()?))
                .build()
                .call()?;
            match response.status().as_u16() {
                200 => {}
                404 | 410 | 204 if input.source.feeder => break,
                202 | 429 | 503 => {
                    let delay = response
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok());
                    wait.pause(delay, cancel)?;
                    continue;
                }
                status => return Err(NetworkError::Status(status)),
            }
            let bytes = response
                .body_mut()
                .with_config()
                .limit(MAX_PAGE_BYTES)
                .read_to_vec()?;
            let outcome = ImportBatch::visit_encoded(&bytes, "Scan", |mut page| {
                page.begin_capture(preview.received(&result.batch) + 1);
                if let Some(dpi) = request.resolution {
                    page.set_dpi(Some([dpi as f32; 2]));
                }
                preview.update(|| Some((page.preview(), page.dimensions())));
                preview.accept(&mut result.batch, page);
                if !input.source.feeder
                    || request.at_limit(preview.received(&result.batch))
                    || cancel.load(Ordering::Relaxed)
                {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })?;
            if outcome.is_break() {
                break;
            }
            wait = PageWait::new();
        }
        Ok(())
    });
    result.canceled = cancel.load(Ordering::Relaxed);
    result.issue = transfer.err().map(ScannerError::from);
    if !result.canceled && result.issue.is_none() && preview.received(&result.batch) == 0 {
        result.issue = Some(if input.source.feeder {
            ScannerError::FeederEmpty
        } else {
            ScannerError::EmptyScan
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_job_on_the_selected_device_can_be_read_or_deleted() {
        let base = "http://127.0.0.1:8080/eSCL";
        for bad in [
            "http://example.org/eSCL/ScanJobs/41",
            "/eSCL/ScanJobs/../status",
            "/eSCL/ScanJobs/",
            "/other",
        ] {
            assert!(job_url(base, bad).is_err());
        }
        assert_eq!(
            job_url(base, "/eSCL/ScanJobs/41").unwrap().path(),
            "/eSCL/ScanJobs/41"
        );
    }
}
