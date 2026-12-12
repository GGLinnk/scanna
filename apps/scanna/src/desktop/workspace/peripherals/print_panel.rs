use super::PrintScope;
use crate::printer::{Orientation, PrintQueue};

pub(in crate::desktop) struct PrintPanel {
    pub(in crate::desktop) visible: bool,
    pub(in crate::desktop) devices: Vec<PrintQueue>,
    pub(in crate::desktop) selection: Option<String>,
    pub(in crate::desktop) orientation: Orientation,
    pub(in crate::desktop) copies: u16,
    pub(in crate::desktop) scope: PrintScope,
    pub(in crate::desktop) range: String,
    pub(in crate::desktop) group: Option<String>,
    pub(in crate::desktop) viewer: super::print_viewer::PrintViewer,
}

impl Default for PrintPanel {
    fn default() -> Self {
        Self {
            visible: false,
            devices: Vec::new(),
            selection: None,
            orientation: Orientation::default(),
            copies: 1,
            scope: PrintScope::All,
            range: String::new(),
            group: None,
            viewer: Default::default(),
        }
    }
}

impl PrintPanel {
    pub(in crate::desktop) fn selected(&self) -> Option<&PrintQueue> {
        let name = self.selection.as_ref()?;
        self.devices
            .iter()
            .find(|queue| &queue.printer.name == name)
    }

    pub(in crate::desktop::workspace) fn refresh(&mut self, devices: Vec<PrintQueue>) {
        // A disappearing destination must never redirect a document to another queue.
        if self.selection.is_none() {
            self.selection = devices
                .iter()
                .find(|queue| queue.printer.is_default)
                .or_else(|| devices.first())
                .map(|queue| queue.printer.name.clone());
        }
        self.devices = devices;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scanna::{Printer, QueueState};

    fn queue(name: &str, is_default: bool) -> PrintQueue {
        PrintQueue {
            printer: Printer {
                name: name.into(),
                is_default,
            },
            state: QueueState::Idle,
            jobs: Some(0),
        }
    }

    #[test]
    fn refresh_never_redirects_a_missing_selection_to_a_new_default() {
        let mut panel = PrintPanel::default();
        panel.refresh(vec![queue("Office", false), queue("Private", true)]);
        assert_eq!(panel.selected().unwrap().printer.name, "Private");
        panel.refresh(vec![queue("Office", true)]);
        assert!(panel.selected().is_none());
        panel.refresh(Vec::new());
        panel.refresh(vec![queue("Office", true)]);
        assert!(panel.selected().is_none());
        panel.refresh(vec![queue("Private", false), queue("Office", true)]);
        assert_eq!(panel.selected().unwrap().printer.name, "Private");
        panel.selection = Some("Office".into());
        panel.refresh(vec![queue("Office", false), queue("Private", true)]);
        assert_eq!(panel.selected().unwrap().printer.name, "Office");
    }
}
