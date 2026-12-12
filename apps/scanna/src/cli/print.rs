use crate::cli::{Options, capture::Completion};
use anyhow::{Context, Result};
use scanna::{Orientation, Page, PrintRequest};

fn recover(pages: &[Page]) -> Result<()> {
    let path = scanna::printer::recover(pages).context("Could not save the scan for review")?;
    super::diagnostic(format_args!("Recovered scan at {}", path.display()));
    super::diagnostic("Move this temporary PDF to a permanent folder before cleanup.");
    Ok(())
}

pub(super) fn retain(error: anyhow::Error, pages: &[Page]) -> anyhow::Error {
    match recover(pages) {
        Ok(()) => error,
        Err(failure) => error.context(format!("{failure:#}")),
    }
}

impl Options {
    pub(super) fn print(
        &self,
        printer: &str,
        pages: Vec<Page>,
        capture: Option<&Completion>,
    ) -> Result<()> {
        if matches!(capture, Some(Completion::Failed(_))) {
            super::diagnostic("Incomplete scan. No print job submitted.");
            return recover(&pages);
        }
        let request = PrintRequest {
            printer: printer.to_owned(),
            pages,
            copies: self.copies.unwrap_or(1),
            orientation: match self.orientation.as_deref() {
                Some("portrait") => Orientation::Portrait,
                Some("landscape") => Orientation::Landscape,
                _ => Orientation::PrinterDefault,
            },
        };
        let job = request.submit().map_err(|error| {
            let error = anyhow::Error::from(error).context("Check the queue before printing again");
            if capture.is_some() {
                retain(error, &request.pages)
            } else {
                error
            }
        })?;
        println!("Print job {job}");
        Ok(())
    }
}
