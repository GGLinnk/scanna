use crate::desktop::workspace::PrintScope;
use eframe::egui::Key;

pub(in crate::desktop) const PRINT_WINDOW: &str = "Print document";
pub(super) const WINDOW_SIZE: [f32; 2] = [864., 516.];
pub(super) const SETTINGS_WIDTH: f32 = 484.;
pub(super) const COLUMN_GAP: f32 = 32.;
pub(super) const PREVIEW_WIDTH: f32 = 248.;
pub(super) const IMAGE_MARGIN: f32 = 16.;
pub(super) const ZOOM_LIMIT: f32 = 4.;
pub(super) const PAGE_OVERLAP: f32 = 0.1;
pub(super) const CORNER: f32 = 6.;
pub(super) const SPINNER: f32 = 20.;
pub(super) const MAX_COPIES: u16 = 999;
pub(super) const SCOPE_PADDING: f32 = 4.;
pub(super) const MINIMUM_COLUMN: f32 = 96.;

pub(super) const SCOPES: [(Key, PrintScope); 5] = [
    (Key::A, PrintScope::All),
    (Key::S, PrintScope::Selection),
    (Key::C, PrintScope::Current),
    (Key::R, PrintScope::Range),
    (Key::G, PrintScope::Group),
];
