use anyhow::{Context, Result, bail};
use scanna::{Page, ScanPreview, ScanProfile, ScanSeries, Scanner, scanner};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Debug)]
pub(crate) struct Interrupted;

impl std::fmt::Display for Interrupted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Scan canceled")
    }
}

impl std::error::Error for Interrupted {}

pub(super) struct Capture {
    pub device: Option<String>,
    pub source: Option<String>,
    pub dpi: Option<i32>,
    pub area: Option<scanna::ScanArea>,
    pub page_limit: Option<u32>,
    pub color: Option<String>,
    pub series: u32,
    pub batches: Option<u32>,
}

impl Capture {
    pub fn run(
        &self,
        profile: &mut ScanProfile,
        mut save: impl FnMut(Vec<Page>, &ScanProfile) -> Result<()>,
    ) -> Result<(Vec<Page>, Option<anyhow::Error>)> {
        let saved = profile.request.as_ref();
        let id = self
            .device
            .as_deref()
            .or_else(|| saved.map(|r| r.scanner_id.as_str()));
        let device = match id {
            Some("sample") => Scanner::sample(),
            Some(id) if id.starts_with("file://") => Scanner::from_file_id(id)?,
            Some(id) if id.starts_with("file:") => Scanner::from_file(std::path::Path::new(
                id.strip_prefix("file:")
                    .context("Expected an absolute local file")?,
            ))?,
            Some(url) if url.starts_with("http://") || url.starts_with("https://") => {
                Scanner::airscan(url)?
            }
            Some(id) => Scanner {
                id: id.into(),
                label: id.into(),
            },
            None => scanner::discover()?
                .into_iter()
                .next()
                .context("No scanner found")?,
        };
        let saved = saved.filter(|r| r.scanner_id == device.id);
        let source_id = self
            .source
            .as_deref()
            .or_else(|| saved.map(|r| r.source_id.as_str()));
        let source = scanner::sources(&device)?
            .into_iter()
            .find(|source| source_id.is_none_or(|id| source.id == id))
            .context("Scan source unavailable")?;
        let mut settings = saved
            .filter(|r| r.source_id == source.id)
            .map(|r| [r.resolution, r.color, r.brightness, r.contrast])
            .unwrap_or_else(|| source.defaults());
        if let Some(dpi) = self.dpi {
            settings[0] = Some(dpi);
        }
        if let Some(color) = &self.color {
            settings[1] = Some(match color.as_str() {
                "mono" => 0,
                "gray" => 2,
                _ => 3,
            });
        }
        let mut request = source
            .request(&device, settings, false)
            .context("Cannot prepare the scan")?;
        if self.dpi.is_some_and(|v| Some(v) != request.resolution)
            || (self.color.is_some() && settings[1] != request.color)
        {
            bail!("The scanner does not advertise the requested resolution or color mode");
        }
        request.area = self.area.or_else(|| {
            saved
                .filter(|r| r.source_id == source.id)
                .and_then(|r| r.area)
        });
        request.page_limit = self
            .page_limit
            .or_else(|| {
                saved
                    .filter(|r| r.source_id == source.id)
                    .and_then(|r| r.page_limit)
            })
            .filter(|&pages| pages != 0);
        if !request.valid_limit() {
            return Err(scanna::ScannerError::PageLimit.into());
        }
        profile.request = Some(request.clone());
        let mut series = ScanSeries::begin(&source, profile.clone());
        if self.series > 1 && series.is_none() {
            bail!("A feeder transfers a full batch. Use --series with a flatbed.");
        }
        let cancel = Arc::<AtomicBool>::default();
        let signal = cancel.clone();
        ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
        if let Some(limit) = self.batches {
            profile.batch.feeder_limit = limit;
            let mut session = ScanSeries::begin_feeder(&source, profile.clone())
                .context("Repeated batches require a feeder source")?;
            while !cancel.load(Ordering::Relaxed) {
                let report =
                    scanner::acquire(request.clone(), cancel.clone(), ScanPreview::new(|_| {}));
                match report {
                    Err(scanna::ScannerError::FeederEmpty) => (),
                    Err(error) => return Err(error.into()),
                    Ok(report) => {
                        let empty = report.batch.pages.is_empty();
                        if !empty {
                            let pages = profile.process(report.batch.pages)?;
                            session.record(pages.len());
                            if !pages.is_empty() {
                                save(pages, profile)?;
                            }
                        }
                        if let Some((path, error)) = report.batch.failures.into_iter().next() {
                            return Err(error).with_context(|| path.display().to_string());
                        }
                        if report.canceled {
                            break;
                        }
                        if let Some(error) = report.issue
                            && !(empty && matches!(error, scanna::ScannerError::FeederEmpty))
                        {
                            return Err(error.into());
                        }
                        if !empty && !session.finish_batch() {
                            break;
                        }
                    }
                }
                let delay = session.feeder_delay();
                let start = std::time::Instant::now();
                while start.elapsed() < delay && !cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            return Ok((Vec::new(), None));
        }
        let mut pages = Vec::new();
        for index in 0..self.series {
            if index > 0 {
                if profile.interval_seconds == 0 {
                    eprintln!("Replace the page and press Enter to scan, or type q to finish.");
                    if !advance(&cancel)? {
                        break;
                    }
                } else {
                    for _ in 0..profile.interval_seconds {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let scan = scanner::acquire(request.clone(), cancel.clone(), ScanPreview::new(|_| {}));
            let result = match scan {
                Ok(result) => result,
                Err(error) if !pages.is_empty() => {
                    return Ok((pages, Some(error.into())));
                }
                Err(error) => return Err(error.into()),
            };
            let batch = match profile.process(result.batch.pages) {
                Ok(batch) => batch,
                Err(error) if !pages.is_empty() => return Ok((pages, Some(error.into()))),
                Err(error) => return Err(error.into()),
            };
            if let Some(series) = &mut series {
                series.record(batch.len());
            }
            pages.extend(batch);
            if let Some(issue) = result.issue {
                return Ok((pages, Some(issue.into())));
            }
            if let Some((file, error)) = result.batch.failures.into_iter().next() {
                return Ok((
                    pages,
                    Some(anyhow::Error::new(error).context(file.display().to_string())),
                ));
            }
            if result.canceled {
                return Ok((pages, Some(anyhow::Error::new(Interrupted))));
            }
        }
        let issue = cancel
            .load(Ordering::Relaxed)
            .then(|| anyhow::Error::new(Interrupted));
        Ok((pages, issue))
    }
}

fn advance(cancel: &AtomicBool) -> Result<bool> {
    use std::sync::mpsc::{self, RecvTimeoutError};
    let (sender, receiver) = mpsc::sync_channel(1);
    // Keep signal handling responsive while a console read is blocked.
    std::thread::Builder::new()
        .name("scanna-stdin".into())
        .spawn(move || {
            let mut line = String::new();
            let reply = std::io::stdin()
                .read_line(&mut line)
                .map(|n| n > 0 && !line.trim().eq_ignore_ascii_case("q"));
            let _ = sender.send(reply);
        })?;
    while !cancel.load(Ordering::Relaxed) {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(reply) => return Ok(reply?),
            Err(RecvTimeoutError::Disconnected) => bail!("The console input thread stopped"),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    Ok(false)
}
