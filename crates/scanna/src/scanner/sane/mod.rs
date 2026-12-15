mod api;
mod defaults;
mod oversized;
mod page_limit;
pub use page_limit::SanePageLimit;
mod options;
pub(super) use options::perform;
pub(super) use worker::query::{discover, list_maintenance, sources};
mod raster;
mod session;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(super) use windows::installed;
mod source;
mod worker;
pub use worker::SaneWorker;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::{
    document::{ImportBatch, Page},
    scanner::{
        Acquisition, Control, ScanPreview, ScanRequest, Scanner, ScannerError, Source, Values,
    },
};

use self::{
    api::{Api, CANCELLED, EOF, NO_DOCS, Parameters, check},
    options::{BRIGHTNESS, CONTRAST, MODE, RESOLUTION},
    raster::Frame,
    session::{Session, text},
};

#[cfg(any(windows, target_os = "macos"))]
pub(super) const PREFIX: &str = "sane+";

#[cfg(target_os = "macos")]
pub(super) fn installed() -> bool {
    std::path::Path::new(api::LIBRARY).is_file()
}

const READ_BUFFER_BYTES: usize = 64 * 1024;
const MONOCHROME: i32 = 0;
const GRAYSCALE: i32 = 2;
const RGB: i32 = 3;

fn read_devices(api: &Api) -> Result<Vec<Scanner>, ScannerError> {
    let mut list = std::ptr::null();
    // The device array remains valid until SANE exits or is asked to enumerate again.
    check(
        unsafe { (api.get_devices)(&mut list, 0) },
        defaults::DISCOVER,
    )?;
    let mut devices = Vec::new();
    while !list.is_null() {
        let Some(device) = (unsafe { (*list).as_ref() }) else {
            break;
        };
        let id = text(device.name);
        let label = format!("{} {}", text(device.vendor), text(device.model))
            .trim()
            .to_owned();
        devices.push(Scanner {
            label: if label.is_empty() { id.clone() } else { label },
            id,
        });
        list = unsafe { list.add(1) };
    }
    Ok(devices)
}

fn read_sources(api: &Api, id: &str) -> Result<Vec<Source>, ScannerError> {
    let session = Session::open(api, id)?;
    let names = source::names(&session);
    let mut sources = Vec::new();
    for name in &names {
        source::select(&session, name)?;
        let label = if name.is_empty() {
            "Scanner default"
        } else {
            name
        };
        if source::can_choose_sides(name, &names)
            && let Some(current) = session.duplex_enabled()
        {
            let describe = |duplex| {
                let id = source::mode_id(name, duplex, &names);
                let sides = if duplex { "two-sided" } else { "one-sided" };
                source_controls(&session, id, format!("{label} ({sides})"), true, duplex)
            };
            let initial = describe(current);
            match session.set_duplex(!current) {
                Ok(()) => {
                    sources.push(initial);
                    sources.push(describe(!current));
                    session.set_duplex(current)?;
                    continue;
                }
                Err(
                    ScannerError::SourceMissing
                    | ScannerError::Sane {
                        status: api::UNSUPPORTED | api::INVALID,
                        ..
                    },
                ) => {
                    if session.duplex_enabled() != Some(current) {
                        session.set_duplex(current)?;
                    }
                }
                Err(error) => return Err(error),
            }
        }
        sources.push(source_controls(
            &session,
            name.clone(),
            label.to_owned(),
            source::is_feeder(name),
            source::is_duplex(name),
        ));
    }
    Ok(sources)
}

fn source_controls(
    session: &Session<'_>,
    id: String,
    label: String,
    feeder: bool,
    duplex: bool,
) -> Source {
    let available: Vec<_> = session
        .strings(MODE)
        .iter()
        .filter_map(|name| mode_index(name))
        .collect();
    let color = session
        .string(MODE)
        .and_then(|name| mode_index(&name))
        .filter(|_| !available.is_empty())
        .map(|current| Control {
            current,
            values: Values::List(available),
        });
    Source {
        id,
        label,
        feeder,
        duplex,
        resolution: session.number(RESOLUTION),
        color,
        brightness: session.number(BRIGHTNESS),
        contrast: session.number(CONTRAST),
    }
}

pub(super) fn acquire(
    reservation: super::acquisition::Reservation,
    request: ScanRequest,
    cancel: &AtomicBool,
    preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    let limit = SanePageLimit::current();
    if let Some(worker) = worker::configured() {
        return worker.acquire(request, cancel, preview, limit);
    }
    super::driver::acquire(reservation, cancel, preview, move |stop, events| {
        let mut batch = ImportBatch::default();
        let api = Api::load()?;
        let issue = transfer(&api, &request, limit, &stop, &events, |image, dpi| {
            append(&mut batch, &events, image, dpi)
        })?;
        Ok(finish(batch, &events, &stop, issue))
    })
}

fn append(
    batch: &mut ImportBatch,
    preview: &ScanPreview,
    image: image::DynamicImage,
    dpi: Option<i32>,
) -> Result<(), ScannerError> {
    let number = preview.received(batch) + 1;
    let mut page = Page::from_image(image, format!("Scan {number:03}"))?;
    page.set_dpi(dpi.map(|value| [value as f32; 2]));
    preview.accept(batch, page)
}

fn finish(
    batch: ImportBatch,
    preview: &ScanPreview,
    cancel: &AtomicBool,
    issue: Option<ScannerError>,
) -> Acquisition {
    let canceled = cancel.load(Ordering::Relaxed);
    let issue = issue.or_else(|| {
        (!canceled && preview.received(&batch) == 0).then_some(ScannerError::EmptyScan)
    });
    Acquisition {
        batch,
        issue,
        canceled,
    }
}

// Return setup failures directly. Preserve every complete page on later errors.
fn transfer(
    api: &Api,
    request: &ScanRequest,
    limit: SanePageLimit,
    cancel: &AtomicBool,
    preview: &ScanPreview,
    mut deliver: impl FnMut(image::DynamicImage, Option<i32>) -> Result<(), ScannerError>,
) -> Result<Option<ScannerError>, ScannerError> {
    let session = Session::open(api, &request.scanner_id)?;
    let names = source::names(&session);
    let (name, duplex) = source::selection(&request.source_id, &names)?;
    source::select(&session, name)?;
    if let Some(enabled) = duplex {
        if !source::can_choose_sides(name, &names) || session.duplex_enabled().is_none() {
            return Err(ScannerError::SourceMissing);
        }
        session.set_duplex(enabled)?;
    }
    if let Some(color) = request.color {
        let setting = session
            .strings(MODE)
            .into_iter()
            .find(|mode| mode_index(mode) == Some(color))
            .ok_or(ScannerError::SourceMissing)?;
        session.set_string(MODE, &setting)?;
    }
    session.set_number(RESOLUTION, request.resolution)?;
    session.set_number(BRIGHTNESS, request.brightness)?;
    session.set_number(CONTRAST, request.contrast)?;
    let dpi = session
        .number(RESOLUTION)
        .map(|value| value.current)
        .filter(|dpi| *dpi > 0)
        .or(request.resolution);
    if let Some(area) = request.area {
        session.set_area(area, dpi)?;
    }
    if duplex.is_some() && session.duplex_enabled() != duplex {
        return Err(ScannerError::SourceMissing);
    }
    let feeder = duplex.is_some() || source::is_feeder(name);
    request.verify_feed(feeder, duplex.unwrap_or_else(|| source::is_duplex(name)))?;
    let mut count = 0;
    let issue = loop {
        if cancel.load(Ordering::Relaxed) {
            break None;
        }
        match read_page(&session, limit, cancel, preview) {
            Ok(Some(image)) => {
                preview.finish_page(|| {
                    Some(crate::scanner::acquisition::preview::sample_page(&image))
                });
                if let Err(error) = deliver(image, dpi) {
                    break Some(error);
                }
                count += 1;
                if !feeder || request.at_limit(count) {
                    break None;
                }
            }
            Ok(None) => break None,
            Err(ScannerError::FeederEmpty) => {
                break (count == 0).then_some(ScannerError::FeederEmpty);
            }
            Err(ScannerError::Sane {
                status: CANCELLED, ..
            }) if cancel.load(Ordering::Relaxed) => break None,
            Err(error) => break Some(error),
        }
    };
    Ok(issue)
}

fn check_frame_start(status: i32, frames: &[Frame]) -> Result<(), ScannerError> {
    // An empty tray ends a batch only between complete pages.
    if status == NO_DOCS && frames.is_empty() {
        return Err(ScannerError::FeederEmpty);
    }
    check(status, "start the scan")
}

fn read_page(
    session: &Session<'_>,
    limit: SanePageLimit,
    cancel: &AtomicBool,
    preview: &ScanPreview,
) -> Result<Option<image::DynamicImage>, ScannerError> {
    let mut frames = Vec::new();
    let mut buffer = vec![0u8; READ_BUFFER_BYTES];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let status = unsafe { (session.api.start)(session.handle) };
        check_frame_start(status, &frames)?;
        let mut params = Parameters::default();
        check(
            unsafe { (session.api.parameters)(session.handle, &mut params) },
            "read scan dimensions",
        )?;
        let last = params.last_frame != 0;
        frames.push(Frame::begin(params, &frames, limit, preview.usage())?);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let mut received = 0;
            // The read buffer is sized to the byte count passed to SANE.
            let status = unsafe {
                (session.api.read)(
                    session.handle,
                    buffer.as_mut_ptr(),
                    buffer.len() as i32,
                    &mut received,
                )
            };
            if status != EOF {
                check(status, "read the scan")?;
            }
            let chunk = usize::try_from(received)
                .ok()
                .and_then(|count| buffer.get(..count))
                .ok_or(ScannerError::Raster)?;
            let frame = frames
                .last_mut()
                .expect("the active frame was just started");
            frame.append(chunk)?;
            if status == EOF {
                frame.dimensions()?;
                if !chunk.is_empty() {
                    preview.note_input();
                }
                break;
            }
            if chunk.is_empty() {
                // A nonblocking read can succeed without returning data.
                std::thread::sleep(super::driver::defaults::POLL);
            } else {
                preview.update(|| raster::preview(&frames));
            }
        }
        if last {
            return raster::decode(&frames).map(Some);
        }
    }
}

fn mode_index(value: &str) -> Option<i32> {
    let value = value.to_ascii_lowercase();
    if value.contains("gray") || value.contains("grey") {
        Some(GRAYSCALE)
    } else if value.contains("color") || value.contains("colour") {
        Some(RGB)
    } else if value.contains("lineart") || value.contains("binary") || value.contains("black") {
        Some(MONOCHROME)
    } else {
        None
    }
}
