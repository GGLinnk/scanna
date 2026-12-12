use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use crate::{
    document::{ExportFormat, ImportBatch, Page},
    printer::{self, PrintRequest},
    scanner::{self, ScanPreview, Scanner},
};

use super::Outcome;

pub(in crate::desktop) enum Operation {
    OcrPack {
        config: Option<PathBuf>,
        install: Option<[PathBuf; 2]>,
    },
    Authorities(PathBuf),
    ColorProfile(PathBuf),
    Import(Vec<PathBuf>),
    DiscoverNetwork,
    Maintenance(Scanner, Option<scanna::Maintenance>),
    ListModels(scanna::ModelServer, Option<String>),
    Adjust {
        pages: Vec<(usize, Page)>,
        cleanup: scanna::Cleanup,
        recognition: scanna::Recognition,
    },
    Recognize(Vec<Page>, scanna::Recognition),
    Analyze(Box<(crate::desktop::layout::Models, Page)>),
    BatchExport {
        password: Option<zeroize::Zeroizing<String>>,
        pages: Vec<Page>,
        profile: Box<scanna::ScanProfile>,
        name: String,
    },
    DiscoverScanners,
    ReadScanSources(Scanner),
    Scan {
        profile: Box<scanna::ScanProfile>,
        cancel: Arc<AtomicBool>,
    },
    DiscoverPrinters,
    Print(PrintRequest),
    Export {
        format: ExportFormat,
        pages: Vec<Page>,
        destination: PathBuf,
        replace: bool,
        encoding: scanna::ExportSettings,
        password: Option<zeroize::Zeroizing<String>>,
    },
}

fn saves_document(format: ExportFormat, pages: &[Page]) -> bool {
    match format {
        ExportFormat::Text => false,
        ExportFormat::SearchablePdf => true,
        _ => !pages
            .iter()
            .flat_map(Page::output_views)
            .any(|view| view.corrected_text().is_some()),
    }
}

impl Operation {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Adjust { .. } => "Processing pages",
            Self::Analyze(_) => "Running local image analysis",
            Self::Recognize(..) => "Reading text locally",
            Self::Maintenance(_, None) => "Reading device actions",
            Self::Maintenance(_, Some(_)) => "Running scanner maintenance",
            Self::ListModels(_, Some(_)) => "Loading local model",
            Self::ListModels(_, None) => "Reading model list",
            Self::DiscoverNetwork => "Finding AirScan devices",
            Self::BatchExport { .. } => "Saving files",
            Self::OcrPack {
                install: Some(_), ..
            } => "Installing recognition models",
            Self::OcrPack { .. } => "Checking installed recognition models",
            Self::Authorities(_) => "Checking AirScan authorities",
            Self::ColorProfile(_) => "Loading scanner color profile",
            Self::Import(_) => "Importing images",
            Self::DiscoverScanners => "Finding scanners",
            Self::ReadScanSources(_) => "Reading scanner settings",
            Self::Scan { profile, .. } if profile.request.as_ref().is_some_and(|r| r.preview) => {
                "Scanning preview"
            }
            Self::Scan { .. } => "Scanning",
            Self::DiscoverPrinters => "Finding printers",
            Self::Print(_) => "Submitting to printer",
            Self::Export { .. } => "Writing export",
        }
    }

    pub(super) fn run(self, scan_preview: ScanPreview) -> Outcome {
        match self {
            Self::Maintenance(device, action) => {
                let result = if let Some(action) = action {
                    device.perform(action).map(|()| Vec::new())
                } else {
                    device.maintenance()
                };
                Outcome::Maintenance(device.id, action, result)
            }
            Self::ListModels(server, name) => {
                let ready = name.map_or(Ok(()), |id| server.load(&id));
                Outcome::Models(server, ready.and_then(|_| server.models()))
            }
            Self::DiscoverNetwork => {
                Outcome::Network(scanner::discover_airscan(std::time::Duration::from_secs(3)))
            }
            Self::Adjust {
                pages,
                cleanup,
                recognition,
            } => Outcome::Adjusted(cleanup.prepare_with(&recognition).and_then(|apply| {
                pages
                    .into_iter()
                    .map(|(index, page)| apply(&page).map(|p| (index, p)))
                    .collect()
            })),
            Self::Analyze(request) => {
                let (models, page) = *request;
                Outcome::Analyzed(models.run(page))
            }
            Self::Recognize(pages, recognition) => {
                Outcome::Recognized(crate::desktop::workspace::Reading::read(pages, recognition))
            }
            Self::BatchExport {
                pages,
                profile,
                name,
                password,
            } => {
                let exported = match password {
                    Some(password) => profile.save_batch_protected(&pages, &name, &password),
                    None => profile.save_batch(&pages, &name),
                };
                Outcome::BatchExport(exported.map(|paths| {
                    let single_document =
                        paths.len() == 1 && saves_document(profile.format, &pages);
                    (paths, single_document.then_some(pages))
                }))
            }
            Self::OcrPack { config, install } => {
                let load = || -> anyhow::Result<scanna::OcrPack> {
                    let path = config.map_or_else(scanna::ProfileStore::path, Ok)?;
                    let directory = scanna::OcrPack::directory_for(&path);
                    Ok(match &install {
                        Some([detector, recognizer]) => {
                            scanna::OcrPack::install(&directory, detector, recognizer)?
                        }
                        None => scanna::OcrPack::open(&directory)?,
                    })
                };
                Outcome::OcrPack(load(), install.is_some())
            }
            Self::Authorities(path) => Outcome::Authorities(Scanner::set_airscan_trust(&path)),
            Self::ColorProfile(path) => Outcome::ColorProfile(scanna::ColorProfile::load(&path)),
            Self::Import(paths) => Outcome::Imported(ImportBatch::from_paths(paths)),
            Self::DiscoverScanners => Outcome::Scanners(scanner::discover()),
            Self::ReadScanSources(device) => Outcome::Sources(scanner::sources(&device)),
            Self::Scan { profile, cancel } => {
                let preview = profile.request.as_ref().is_some_and(|r| r.preview);
                Outcome::Scanned {
                    preview,
                    result: profile.acquire(cancel, scan_preview),
                }
            }
            Self::DiscoverPrinters => Outcome::Printers(printer::queues()),
            Self::Print(request) => Outcome::Printed(printer::submit(request)),
            Self::Export {
                format,
                pages,
                destination,
                replace,
                password,
                encoding,
            } => Outcome::Exported(
                format
                    .write_with(
                        &pages,
                        &destination,
                        &encoding,
                        replace,
                        password.as_ref().map(|p| p.as_str()),
                    )
                    .map(|()| (destination, saves_document(format, &pages).then_some(pages))),
            ),
        }
    }
}
