mod completion;
mod controls;
mod defaults;
mod error;
mod progress;
pub(crate) use error::Interrupted;
pub(super) use progress::Progress;

use anyhow::{Context, Result, bail};
pub(super) use completion::Completion;
use controls::Controls;
use scanna::{Page, ScanPreview, ScanProfile, ScanSeries, Scanner, scanner};
use std::{
    num::NonZeroU32,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) struct Capture {
    pub device: Option<String>,
    pub source: Option<String>,
    pub dpi: Option<i32>,
    pub area: Option<super::arguments::ScanBounds>,
    pub lengths: [Option<super::arguments::ScanLength>; 2],
    pub page_limit: Option<u32>,
    pub back: scanna::DuplexBack,
    pub skip_blank_backs: bool,
    pub progress: Option<Progress>,
    pub copies: Option<scanna::PageCopies>,
    pub group_controls: bool,
    pub color: Option<String>,
    pub series: u32,
    pub batches: Option<u32>,
}

impl Capture {
    pub fn run(
        &self,
        profile: &mut ScanProfile,
        edit: Option<&super::placement::ScanEdit>,
        save: impl FnMut(Vec<Page>, &ScanProfile) -> Result<()>,
    ) -> Result<(Vec<Page>, Completion)> {
        let source = self.prepare(profile)?;
        if self.back != scanna::DuplexBack::AsScanned && !(source.feeder && source.duplex) {
            bail!("Choose a duplex feeder to use --rotate-backs");
        }
        if self.skip_blank_backs {
            super::blank_backs::check_cleanup(profile)?;
            if !(source.feeder && source.duplex) {
                bail!("Choose a duplex feeder to use --skip-blank-backs");
            }
        }
        if let Some(edit) = edit {
            *profile = edit.prepare(profile)?;
        }
        let series = if let Some(limit) = self.batches {
            profile.batch.feeder_limit = limit;
            Some(
                ScanSeries::begin_feeder(&source, profile.clone())
                    .context("Repeated batches require a feeder source")?,
            )
        } else if source.feeder {
            if self.series != 1 {
                bail!("A feeder transfers a full batch. Use --series with a flatbed.");
            }
            None
        } else {
            Some(
                ScanSeries::begin_flatbed(&source, profile.clone(), NonZeroU32::new(self.series))
                    .context("Invalid flatbed series settings")?,
            )
        };
        let cancel = Arc::<AtomicBool>::default();
        let signal = Arc::clone(&cancel);
        ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
        let mut pages = Vec::new();
        let completion = self
            .collect(
                series,
                profile,
                &cancel,
                Controls::new(self.group_controls),
                &mut pages,
                save,
            )
            .unwrap_or_else(Completion::Failed);
        Ok((pages, completion))
    }

    fn prepare(&self, profile: &mut ScanProfile) -> Result<scanna::Source> {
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
        let saved = saved.filter(|r| source_id == Some(r.source_id.as_str()));
        let requested_color = self.color.as_deref().map(|name| match name {
            "mono" => 0,
            "gray" => 2,
            "gray16" => scanner::AIRSCAN_GRAY16,
            "rgb48" => scanner::AIRSCAN_RGB48,
            _ => 3,
        });
        let dpi = self.dpi.or_else(|| saved.and_then(|r| r.resolution));
        let color = requested_color.or_else(|| saved.and_then(|r| r.color));
        let mut sources = scanner::sources(&device)?;
        let index = if let Some(saved) = saved {
            let mut selected = saved.clone();
            selected.resolution = dpi;
            selected.color = color;
            device.restore_source(&sources, &selected)
                .context("Saved source settings unavailable. Choose a compatible source or update the profile.")?
        } else {
            device
                .source_index(&sources, source_id, dpi, color)
                .context("Scan source unavailable for the requested resolution and color")?
        };
        let source = sources.swap_remove(index);
        let mut settings = saved
            .map(scanna::ScanRequest::settings)
            .unwrap_or_else(|| source.defaults());
        if let Some(dpi) = self.dpi {
            settings[0] = Some(dpi);
        }
        if let Some(color) = requested_color {
            settings[1] = Some(color);
        }
        let mut request = source
            .request(&device, settings, false)
            .context("Cannot prepare the scan")?;
        if self.dpi.is_some_and(|v| Some(v) != request.resolution)
            || (self.color.is_some() && settings[1] != request.color)
        {
            bail!("The scanner does not advertise the requested resolution or color mode");
        }
        let area = match self.area {
            Some(bounds) => bounds.resolve(request.resolution)?,
            None => saved.and_then(|r| r.area),
        };
        request.area = super::arguments::ScanLength::apply(area, self.lengths, request.resolution)?;
        request.area_pixels()?;
        request.page_limit = self
            .page_limit
            .or_else(|| saved.and_then(|r| r.page_limit))
            .filter(|&pages| pages != 0);
        if !request.valid_limit() {
            return Err(scanna::ScannerError::PageLimit.into());
        }
        profile.request = Some(request);
        Ok(source)
    }

    fn receive(
        &self,
        profile: &ScanProfile,
        cancel: &Arc<AtomicBool>,
        pages: &mut Vec<Page>,
        repeated: bool,
    ) -> Result<bool> {
        // The CLI keeps the output pages until it can save the complete document.
        let mut events = ScanPreview::new(|_| {}).count_streamed_pages();
        if let Some(progress) = &self.progress {
            events = progress.observe(events);
        }
        let append = profile.prepare_processing()?;
        let writer = if let Some(copies) = &self.copies {
            let watched = self
                .progress
                .as_ref()
                .map(|progress| progress.observe_copies(copies));
            let (observed, task) = watched.as_ref().unwrap_or(copies).attach(profile, events)?;
            events = observed;
            Some(task)
        } else {
            None
        };
        let mut failed = None;
        let mut deferred = Vec::new();
        let transfer =
            profile.acquire_with_pages(self.back, Arc::clone(cancel), events, |_, page| {
                // Incomplete duplex transfers must keep even apparently blank backs.
                if self.skip_blank_backs {
                    deferred.push(page);
                } else if failed.is_none()
                    && let Err(error) = append(page, pages)
                {
                    failed = Some(error);
                    cancel.store(true, Ordering::Relaxed);
                }
            });
        let copies = writer
            .map(|task| progress::finish_copies(task, self.progress.as_ref()))
            .transpose();
        if let Some(error) = failed {
            return Err(error.into());
        }
        let transfer = match transfer {
            Err(scanna::ScannerError::FeederEmpty) if repeated => return Ok(false),
            Err(_) if cancel.load(Ordering::Relaxed) => return Err(Interrupted.into()),
            Err(error) => return Err(error.into()),
            Ok(transfer) => transfer,
        };
        let captured = transfer.delivered != 0;
        let mut report = scanna::Acquisition {
            batch: scanna::ImportBatch {
                pages: deferred,
                failures: transfer.failures,
            },
            issue: transfer.issue,
            canceled: transfer.canceled || cancel.load(Ordering::Relaxed),
        };
        if self.skip_blank_backs {
            report.skip_blank_backs();
            for page in report.batch.pages {
                append(page, pages)?;
            }
        }
        if report.canceled || cancel.load(Ordering::Relaxed) {
            return Err(Interrupted.into());
        }
        if let Some((path, error)) = report.batch.failures.into_iter().next() {
            return Err(error).with_context(|| path.display().to_string());
        }
        if let Some(error) = report.issue
            && !(repeated && !captured && matches!(error, scanna::ScannerError::FeederEmpty))
        {
            return Err(error.into());
        }
        if !captured && !repeated {
            bail!("The scanner returned no pages");
        }
        copies?;
        Ok(captured)
    }

    fn collect(
        &self,
        mut series: Option<ScanSeries>,
        profile: &ScanProfile,
        cancel: &Arc<AtomicBool>,
        mut controls: Controls,
        pages: &mut Vec<Page>,
        mut save: impl FnMut(Vec<Page>, &ScanProfile) -> Result<()>,
    ) -> Result<Completion> {
        let repeated = series.as_ref().and_then(ScanSeries::batches).is_some();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Interrupted.into());
            }
            if let Some(session) = &mut series {
                session.start_transfer();
            }
            let current = series.as_ref().map_or(profile, ScanSeries::profile);
            let before = pages.len();
            let captured = self.receive(current, cancel, pages, repeated)?;
            if captured && let Some(session) = &mut series {
                session.record(pages.len() - before);
            }
            if repeated && !pages.is_empty() {
                save(
                    std::mem::take(pages),
                    series.as_ref().map_or(profile, ScanSeries::profile),
                )?;
            }
            let Some(session) = &mut series else {
                return Ok(Completion::Complete);
            };
            if captured && !session.finish_capture() {
                return Ok(Completion::Complete);
            }
            if !controls.advance(session, cancel)? {
                return Ok(Completion::Stopped);
            }
        }
    }
}
