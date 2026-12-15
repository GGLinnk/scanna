//! Group names share the first command's baseline and never join keyboard navigation.

use super::{
    Command::{self, *},
    Entry,
    defaults::*,
    egui, theme,
};

pub(super) fn heading(command: Command) -> Option<&'static str> {
    Some(match command {
        Open => "Input",
        Export => "Export",
        Protect => "PDF & print",
        Profiles => "Application",
        Undo => "History",
        SelectAll => "Selection",
        Group => "Grouping",
        Remove => "Removal",
        Scan => "Capture",
        Series => "Series",
        RotateBacks => "Duplex",
        Refresh => "Devices",
        Left => "Orientation",
        Book => "Areas",
        Earlier => "Order",
        Insert => "Scanning",
        Process => "Image",
        Read => "Analysis",
        Fit => "Preview",
        GoToPage => "Navigation",
        Details => "Activity",
        Appearance(egui::ThemePreference::System) => "Theme",
        _ => return None,
    })
}

pub(super) struct Sections {
    row_height: f32,
    padding: f32,
}

impl Sections {
    pub(super) fn fit(entries: &[Entry], height: f32) -> Self {
        let rows = entries.len() as f32;
        let boundaries = entries
            .iter()
            .skip(1)
            .filter(|entry| heading(entry.2).is_some())
            .count() as f32;
        let edges = (boundaries + boundaries).max(1.);
        let padding = ((height - rows * theme::CONTROL_HEIGHT) / edges)
            .floor()
            .clamp(SECTION_PADDING_MIN, SECTION_PADDING_MAX);

        // Whole steps keep successive rows on physical pixels at fractional display scales.
        let available = (height - edges * padding) / rows;
        let row_height = ((available / ROW_HEIGHT_STEP).floor() * ROW_HEIGHT_STEP)
            .clamp(theme::CONTROL_HEIGHT, ROW_HEIGHT_MAX);
        Self {
            row_height,
            padding,
        }
    }

    pub(super) fn row(
        &self,
        ui: &mut egui::Ui,
        row: usize,
        command: Command,
        content: impl FnOnce(&mut egui::Ui, f32) -> egui::Response,
    ) -> egui::Response {
        let heading = heading(command);
        if row != 0 && heading.is_some() {
            theme::group_boundary(ui, self.padding);
        }
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), self.row_height),
            layout,
            |ui| {
                ui.spacing_mut().item_spacing.x = SECTION_GAP;
                ui.allocate_ui_with_layout(
                    egui::vec2(SECTION_WIDTH, self.row_height),
                    layout,
                    |ui| {
                        ui.set_width(SECTION_WIDTH);
                        if let Some(name) = heading {
                            ui.add_space(SECTION_TEXT_INSET);
                            let title =
                                theme::emphasis(name).color(theme::palette(ui.ctx()).accent);
                            ui.add(egui::Label::new(title).selectable(false));
                        }
                    },
                );
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    content(ui, self.row_height)
                })
                .inner
            },
        )
        .inner
    }
}
