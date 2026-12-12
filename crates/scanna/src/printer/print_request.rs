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
