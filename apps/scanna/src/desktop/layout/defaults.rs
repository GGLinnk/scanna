use crate::document::ExportFormat;

pub(super) const SKIP_BACKS_HINT: &str =
    "Skip blank backs before cropping. Keep every front. Switching sources resets this choice.";
pub(super) const ALL_BLANKS_HINT: &str =
    "Turn off Remove blank pages in Adjust to skip only blank backs.";
pub(super) const BACK_SIDE_HINT: &str =
    "Turn each back 180° before cropping. Switching sources resets this choice.";
pub(super) const SCANNER_WIDTH: f32 = 320.0;
pub(super) const NARROW_SCANNER_WIDTH: f32 = 280.;
pub(super) const EXISTING_GROUP_ROWS: f32 = 3.;
pub(super) const WORKSPACE_GUTTER: i8 = 20;
pub(super) const ROOMY_MARGIN: i8 = 12;
pub(super) const ROOMY_HEIGHT: f32 = 720.;
// Reserve the extra line and its spacing only above the feeder fields' full height.
pub(super) const FEEDER_HEADING_MIN_WINDOW_HEIGHT: f32 = 756.;
pub(super) const COMPACT_SCANNER_WIDTH: f32 = 252.0;
pub(super) const MAX_SCANNER_WIDTH: f32 = 380.0;
pub(super) const MIN_PREVIEW_WIDTH: f32 = 600.0;
pub(super) const COMPACT_WINDOW_WIDTH: f32 = 1000.0;
pub(super) const TITLE_HEIGHT: f32 = 38.;
pub(super) const MARKER_OFFSET: f32 = 16.;
pub(super) const MARKER_RADIUS: f32 = 10.;
pub(super) const HEADER_MARGIN: i8 = 7;
pub(super) const STRIP_MARGIN: i8 = 8;
pub(super) const STATUS_MARGIN: i8 = 4;
pub(super) const STATUS_ICON_SIZE: f32 = 18.;
pub(super) const STATUS_SPINNER_SIZE: f32 = 14.;
pub(super) const CLOSE_DOCUMENT_SIZE: [f32; 2] = [470., 188.];
pub(super) const CLOSE_ACTION_GAP: f32 = 12.;
pub(super) const DRIVER_STATUS_REFRESH: std::time::Duration = std::time::Duration::from_secs(1);
pub(in crate::desktop) const READING_WINDOW: &str = "Recognized text";
pub(super) const READING_SIZE: [f32; 2] = [580., 460.];
pub(super) const DETAILS_TITLE: &str = "Operation details";
pub(super) const FILE_REPORT_SIZE: [f32; 2] = [640., 480.];
pub(super) const FILE_REPORT_ROWS: f32 = 5.;
pub(super) const REPORT_FOLDER_SHARE: f32 = 0.4;
pub(super) fn details_shortcut() -> eframe::egui::KeyboardShortcut {
    use eframe::egui::{Key, KeyboardShortcut, Modifiers};
    KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::D)
}
pub(super) const DETAILS_SIZE: [f32; 2] = [540., 360.];
pub(super) const MIN_TOOL_WIDTH: f32 = 500.;
pub(super) const MIN_TOOL_HEIGHT: f32 = 370.;

pub(super) const QUICK_FORMATS: [ExportFormat; 4] = [
    ExportFormat::Pdf,
    ExportFormat::Tiff,
    ExportFormat::Png,
    ExportFormat::Jpeg,
];
