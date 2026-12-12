use std::path::PathBuf;

use crate::{
    document::{DocumentError, ImportBatch},
    printer::{PrintQueue, PrinterError},
    scanner::{Acquisition, Scanner, ScannerError, Source},
};

pub(in crate::desktop) type AdjustmentResult =
    Result<Vec<(usize, Option<crate::document::Page>)>, DocumentError>;

type Exported<Destination = PathBuf> = (Destination, Option<Vec<crate::document::Page>>);

pub(in crate::desktop) enum Outcome {
    OcrPack(anyhow::Result<scanna::OcrPack>, bool),
    Authorities(Result<(), scanna::scanner::NetworkError>),
    ColorProfile(Result<scanna::ColorProfile, DocumentError>),
    Adjusted(AdjustmentResult),
    Maintenance(
        String,
        Option<scanna::Maintenance>,
        Result<Vec<scanna::Maintenance>, ScannerError>,
    ),
    Models(
        scanna::ModelServer,
        Result<Vec<scanna::ModelInfo>, scanna::ModelError>,
    ),
    Analyzed(anyhow::Result<String>),
    Recognized(Result<Box<crate::desktop::workspace::Reading>, DocumentError>),
    Network(Result<Vec<Scanner>, ScannerError>),
    BatchExport(Result<Exported<Vec<PathBuf>>, scanna::BatchFailure>),
    Imported(ImportBatch),
    Scanners(Result<Vec<Scanner>, ScannerError>),
    Sources(Result<Vec<Source>, ScannerError>),
    Scanned {
        preview: bool,
        copies: Option<Result<Vec<PathBuf>, scanna::BatchFailure>>,
        result: Result<Acquisition, ScannerError>,
    },
    Printers(Result<Vec<PrintQueue>, PrinterError>),
    Printed(Result<i32, PrinterError>),
    Exported(Result<Exported, DocumentError>),
    Interrupted,
}
