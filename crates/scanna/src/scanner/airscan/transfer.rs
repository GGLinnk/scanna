use super::{
    AirScanTimeouts, NetworkError, agent, capabilities,
    defaults::{CANCEL_POLL, MAX_PAGE_BYTES},
    retry::PageWait,
};
use crate::scanner::{AIRSCAN_GRAY16, AIRSCAN_RGB48, AirScanModeMismatch};
use crate::{Acquisition, ImportBatch, Page, ScanPreview, ScanRequest, ScannerError};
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

// One worker owns DELETE even when NextDocument is blocked.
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
                if cancel.load(Ordering::Relaxed) {
                    // A device may accept DELETE but leave NextDocument open.
                    // Reuse the job's TLS policy in a fresh pool.
                    let cleanup = ureq::Agent::new_with_config(client.config().clone());
                    client.clone().shutdown();
                    release(&cleanup, job)
                } else {
                    release(client, job)
                }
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

fn check_precision(code: Option<i32>, page: &Page, number: usize) -> Result<(), NetworkError> {
    let Some(mode @ (AIRSCAN_RGB48 | AIRSCAN_GRAY16)) = code else {
        return Ok(());
    };
    if u32::from(page.bits_per_channel()) == u16::BITS
        && page.has_color_channels() == (mode == AIRSCAN_RGB48)
    {
        return Ok(());
    }
    Err(AirScanModeMismatch {
        page: number,
        requested_mode: mode,
        bits_per_channel: page.bits_per_channel(),
        has_color_channels: page.has_color_channels(),
    }
    .into())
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
    let limits = AirScanTimeouts::current();
    let client = agent(base, limits)?;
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
    let color = input.color(request);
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
        let mut wait = PageWait::new(limits);
        while !cancel.load(Ordering::Relaxed) {
            let (headers, page) = wait.remaining()?;
            let mut response = client
                .get(&next)
                .config()
                .timeout_recv_response(Some(headers))
                .timeout_global(Some(page))
                .build()
                .call()?;
            wait.remaining()?;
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
            let page_limits = preview.page_limits();
            let input_bound = page_limits.bytes.get().min(MAX_PAGE_BYTES);
            if let Some(length) = response.body().content_length()
                && let Err(error) = page_limits.check_input(length)
            {
                result.issue = Some(error.into());
                break;
            }
            let bytes = match response
                .body_mut()
                .with_config()
                .limit(input_bound)
                .read_to_vec()
            {
                Ok(bytes) => bytes,
                Err(ureq::Error::BodyExceedsLimit(_)) if input_bound == page_limits.bytes.get() => {
                    result.issue = Some(crate::PageLimitExceeded::Input(page_limits.bytes).into());
                    break;
                }
                Err(error) => return Err(error.into()),
            };
            wait.check_body()?;
            let outcome = crate::document::decode::visit_encoded(
                &bytes,
                "Scan",
                |size| preview.check_size(size),
                |mut page| {
                    let number = preview.received(&result.batch) + 1;
                    let precision = check_precision(color, &page, number);
                    page.begin_capture(number);
                    if let Some(dpi) = request.resolution {
                        page.set_dpi(Some([dpi as f32; 2]));
                    }
                    preview.update(|| Some((page.preview(), page.dimensions())));
                    if let Err(error) = preview.accept(&mut result.batch, page) {
                        result.issue = Some(error);
                        return ControlFlow::Break(Ok(()));
                    }
                    // Keep the received face even if the scanner silently changed its mode.
                    if precision.is_err()
                        || !input.source.feeder
                        || request.at_limit(preview.received(&result.batch))
                        || cancel.load(Ordering::Relaxed)
                    {
                        ControlFlow::Break(precision)
                    } else {
                        ControlFlow::Continue(())
                    }
                },
            );
            match outcome {
                Ok(ControlFlow::Continue(())) => {}
                Ok(ControlFlow::Break(precision)) => {
                    precision?;
                    break;
                }
                Err(ScannerError::Snapshot(error)) => return Err(error.into()),
                Err(error) => {
                    result.issue = Some(error);
                    break;
                }
            }
            wait = PageWait::new(limits);
        }
        Ok(())
    });
    result.canceled = cancel.load(Ordering::Relaxed);
    if result.issue.is_none() {
        result.issue = transfer.err().map(ScannerError::from);
    }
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
    fn requested_precision_checks_the_decoded_channels_and_depth() {
        use image::DynamicImage;
        let gray = Page::from_image(DynamicImage::new_luma16(2, 1), "Gray".into()).unwrap();
        let rgb = Page::from_image(DynamicImage::new_rgb16(2, 1), "Color".into()).unwrap();
        let reduced = Page::from_image(DynamicImage::new_rgb8(2, 1), "Reduced".into()).unwrap();
        assert!(rgb.has_color_channels());
        assert!(!gray.has_color_channels());
        assert!(check_precision(Some(AIRSCAN_RGB48), &rgb, 1).is_ok());
        assert!(check_precision(Some(AIRSCAN_GRAY16), &gray, 1).is_ok());
        assert!(check_precision(Some(AIRSCAN_RGB48), &gray, 1).is_err());
        assert!(check_precision(Some(AIRSCAN_GRAY16), &rgb, 1).is_err());
        assert!(check_precision(Some(3), &reduced, 1).is_ok());
        let err = check_precision(Some(AIRSCAN_RGB48), &reduced, 2).unwrap_err();
        let mismatch = err.mode_mismatch().unwrap();
        assert_eq!(mismatch.page, 2);
        assert_eq!(mismatch.requested_mode, AIRSCAN_RGB48);
        assert_eq!(mismatch.bits_per_channel, 8);
        assert!(mismatch.has_color_channels);
        assert!(NetworkError::Job.mode_mismatch().is_none());
        let NetworkError::Decode(details) = err else {
            panic!("Expected an image error")
        };
        assert!(details.to_string().contains("Page 2 arrived as 8-bit RGB"));
    }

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
