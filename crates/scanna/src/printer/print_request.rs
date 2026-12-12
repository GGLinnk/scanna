use crate::document::Page;

pub struct PrintRequest {
    pub printer: String,
    pub pages: Vec<Page>,
    pub copies: u16,
    pub orientation: Orientation,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    #[default]
    PrinterDefault,
    Portrait,
    Landscape,
}

impl Orientation {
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
