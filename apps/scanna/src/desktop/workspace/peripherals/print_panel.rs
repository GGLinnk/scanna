use crate::printer::{Orientation, Printer};

pub(in crate::desktop) struct PrintPanel {
    pub(in crate::desktop) visible: bool,
    pub(in crate::desktop) devices: Vec<Printer>,
    pub(in crate::desktop) device: usize,
    pub(in crate::desktop) orientation: Orientation,
    pub(in crate::desktop) copies: u16,
    pub(in crate::desktop) selected_only: bool,
}

impl Default for PrintPanel {
    fn default() -> Self {
        Self {
            visible: false,
            devices: Vec::new(),
            device: 0,
            orientation: Orientation::default(),
            copies: 1,
            selected_only: false,
        }
    }
}
