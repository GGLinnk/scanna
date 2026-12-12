use std::path::PathBuf;

use crate::{
    document::{DocumentError, ImportBatch},
    printer::{Printer, PrinterError},
    scanner::{Acquisition, Scanner, ScannerError, Source},
};

pub(in crate::desktop) enum Outcome {
    Imported(ImportBatch),
    Scanners(Result<Vec<Scanner>, ScannerError>),
    Sources(Result<Vec<Source>, ScannerError>),
    Scanned {
        preview: bool,
        result: Result<Acquisition, ScannerError>,
    },
    Printers(Result<Vec<Printer>, PrinterError>),
    Printed(Result<i32, PrinterError>),
    Exported(Result<PathBuf, DocumentError>),
    Interrupted,
}
