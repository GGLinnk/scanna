use super::PrinterError;
use crate::document::Page;

/// An ordered print job for a single queue.
pub struct PrintRequest {
    /// Exact name returned by printer discovery.
    pub printer: String,
    /// Pages in submission order.
    pub pages: Vec<Page>,
    /// Number of copies requested.
    pub copies: u16,
    /// Physical orientation requested from the driver.
    pub orientation: Orientation,
}

impl PrintRequest {
    /// Returns one copy in print order without contacting the queue.
    ///
    /// # Errors
    ///
    /// An empty request cannot be previewed.
    pub fn preview(&self) -> Result<super::PrintPreview<'_>, crate::PageSelectionError> {
        super::PrintPreview::all(&self.pages)
    }

    /// Submits the ordered document once without consuming its pages.
    ///
    /// The caller can keep the document open or call [`super::recover`] after an error.
    /// Check the queue before retrying a job whose final status is unknown.
    ///
    /// # Errors
    ///
    /// Empty input, missing queues, rendering failures and spooler errors prevent confirmation.
    pub fn submit(&self) -> Result<i32, PrinterError> {
        if self.pages.is_empty() {
            return Err(PrinterError::EmptyDocument);
        }
        #[cfg(windows)]
        return super::spooler::submit(self);
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        return super::cups::submit(self);
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        Err(PrinterError::Unsupported)
    }
}

/// Paper orientation for a print job.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Use the queue preference.
    #[default]
    PrinterDefault,
    /// Place the short side at the top.
    Portrait,
    /// Place the long side at the top.
    Landscape,
}

impl Orientation {
    /// All orientation choices in display order.
    pub const ALL: [Self; 3] = [Self::PrinterDefault, Self::Portrait, Self::Landscape];

    /// Returns the orientation label shown before submitting a print job.
    pub fn label(self) -> &'static str {
        match self {
            Self::PrinterDefault => "Printer default",
            Self::Portrait => "Portrait",
            Self::Landscape => "Landscape",
        }
    }
}
