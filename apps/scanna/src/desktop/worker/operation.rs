use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use crate::{
    document::{ExportFormat, ImportBatch, Page},
    printer::{self, PrintRequest},
    scanner::{self, ScanPreview, ScanRequest, Scanner},
};

use super::Outcome;

pub(in crate::desktop) enum Operation {
    Import(Vec<PathBuf>),
    DiscoverNetwork,
    Adjust {
        pages: Vec<(usize, Page)>,
        cleanup: scanna::Cleanup,
    },
    Recognize(Vec<Page>),
    BatchExport {
        pages: Vec<Page>,
        format: ExportFormat,
        plan: scanna::OutputPlan,
    },
    DiscoverScanners,
    ReadScanSources(Scanner),
    Scan {
        request: ScanRequest,
        cancel: Arc<AtomicBool>,
    },
    DiscoverPrinters,
    Print(PrintRequest),
    Export {
        format: ExportFormat,
        pages: Vec<Page>,
        destination: PathBuf,
        replace: bool,
        password: Option<zeroize::Zeroizing<String>>,
    },
}

impl Operation {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Adjust { .. } => "Processing pages",
            Self::Recognize(_) => "Reading text locally",
            Self::DiscoverNetwork => "Finding AirScan devices",
            Self::BatchExport { .. } => "Saving files",
            Self::Import(_) => "Importing images",
            Self::DiscoverScanners => "Finding scanners",
            Self::ReadScanSources(_) => "Reading scanner settings",
            Self::Scan { request, .. } if request.preview => "Scanning preview",
            Self::Scan { .. } => "Scanning",
            Self::DiscoverPrinters => "Finding printers",
            Self::Print(_) => "Submitting to printer",
            Self::Export { .. } => "Writing export",
        }
    }

    pub(super) fn run(self, scan_preview: ScanPreview) -> Outcome {
        match self {
            Self::DiscoverNetwork => {
                Outcome::Network(scanner::discover_airscan(std::time::Duration::from_secs(3)))
            }
            Self::Adjust { pages, cleanup } => {
                Outcome::Adjusted(cleanup.prepare().and_then(|apply| {
                    pages
                        .into_iter()
                        .map(|(index, page)| apply(&page).map(|p| (index, p)))
                        .collect()
                }))
            }
            Self::Recognize(pages) => Outcome::Recognized((|| {
                let engine = scanna::LocalOcr::new()?;
                let mut text = Vec::new();
                for page in pages {
                    text.push(engine.read(&page)?.text());
                }
                Ok(text.join("\n\n"))
            })()),
            Self::BatchExport {
                pages,
                format,
                plan,
            } => Outcome::BatchExport((|| {
                let title = if plan.template.contains("{title}") && !pages.is_empty() {
                    scanna::LocalOcr::new()?.read(&pages[0])?.text()
                } else {
                    String::new()
                };
                plan.save(&pages, format, &title)
            })()),
            Self::Import(paths) => Outcome::Imported(ImportBatch::from_paths(paths)),
            Self::DiscoverScanners => Outcome::Scanners(scanner::discover()),
            Self::ReadScanSources(device) => Outcome::Sources(scanner::sources(&device)),
            Self::Scan { request, cancel } => {
                let preview = request.preview;
                Outcome::Scanned {
                    preview,
                    result: scanner::acquire(request, cancel, scan_preview),
                }
            }
            Self::DiscoverPrinters => Outcome::Printers(printer::discover()),
            Self::Print(request) => Outcome::Printed(printer::submit(request)),
            Self::Export {
                format,
                pages,
                destination,
                replace,
                password,
            } => Outcome::Exported(
                match (password, replace) {
                    (Some(password), true) => {
                        format.write_protected(&pages, &destination, &password)
                    }
                    (Some(password), false) => {
                        format.write_protected_new(&pages, &destination, &password)
                    }
                    (None, true) => format.write(&pages, &destination),
                    (None, false) => format.write_new(&pages, &destination),
                }
                .map(|()| (destination, (format != ExportFormat::Text).then_some(pages))),
            ),
        }
    }
}
