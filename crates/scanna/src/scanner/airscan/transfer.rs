use super::{NetworkError, agent, capabilities};
use crate::{Acquisition, ImportBatch, Page, ScanPreview, ScanRequest, ScannerError};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use url::Url;

const MAX_PAGE_BYTES: u64 = 512 * 1024 * 1024;
const READY_TIMEOUT: Duration = Duration::from_secs(60);
const RETRY_DELAY: Duration = Duration::from_millis(250);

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
    let client = agent();
    let input = capabilities(&client, base)?
        .into_iter()
        .find(|c| c.source.id == request.source_id)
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
    let mut started = Instant::now();
    let transfer = (|| -> Result<(), NetworkError> {
        while !cancel.load(Ordering::Relaxed) {
            let mut response = client.get(&next).call()?;
            match response.status().as_u16() {
                200 => {}
                404 | 410 | 204 if input.source.feeder => break,
                503 | 202 if started.elapsed() < READY_TIMEOUT => {
                    std::thread::sleep(RETRY_DELAY);
                    continue;
                }
                status => return Err(NetworkError::Status(status)),
            }
            let bytes = response
                .body_mut()
                .with_config()
                .limit(MAX_PAGE_BYTES)
                .read_to_vec()?;
            let mut page =
                Page::from_encoded(&bytes, format!("Scan {:03}", result.batch.pages.len() + 1))?;
            if let Some(dpi) = request.resolution {
                page.set_dpi(Some([dpi as f32; 2]));
            }
            preview.update(|| Some((page.preview(), page.dimensions())));
            preview.completed(&page);
            result.batch.pages.push(page);
            if !input.source.feeder || request.at_limit(result.batch.pages.len()) {
                break;
            }
            started = Instant::now();
        }
        Ok(())
    })();
    let cleanup = client
        .delete(job)
        .call()
        .map_err(NetworkError::from)
        .and_then(|r| {
            if r.status().is_success() || matches!(r.status().as_u16(), 404 | 410) {
                Ok(())
            } else {
                Err(NetworkError::Status(r.status().as_u16()))
            }
        });
    result.canceled = cancel.load(Ordering::Relaxed);
    result.issue = transfer.and(cleanup).err().map(ScannerError::from);
    if !result.canceled && result.issue.is_none() && result.batch.pages.is_empty() {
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
