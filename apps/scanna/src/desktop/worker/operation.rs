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
    },
}

impl Operation {
    pub(super) fn label(&self) -> &'static str {
        match self {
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
            } => Outcome::Exported(format.write(&pages, &destination).map(|()| destination)),
        }
    }
}
