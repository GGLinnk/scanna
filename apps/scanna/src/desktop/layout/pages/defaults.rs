pub(super) const FINDER_WINDOW: &str = "Select group";
pub(super) const FINDER_SIZE: [f32; 2] = [440., 360.];
pub(super) const QUICK_GROUPS: usize = 4;
pub(super) const GROUP_MENU_WIDTH: f32 = 252.;
pub(super) const GROUP_WINDOW: &str = "Group pages";
pub(super) const GROUP_SIZE: [f32; 2] = [424., 214.];
pub(super) const MOVE_WINDOW: &str = "Move pages";
pub(super) const MOVE_SIZE: [f32; 2] = [440., 220.];
pub(super) const SELECTION_WINDOW: &str = "Select pages";
pub(super) const SELECTION_SIZE: [f32; 2] = [464., 324.];
pub(super) const TILE_WIDTH: f32 = 184.0;
pub(super) const TILE_HEIGHT: f32 = 46.0;
pub(super) const THUMBNAIL_EDGE: f32 = 32.0;
pub(super) const TOOLS_MIN_WIDTH: f32 = 608.0;
pub(super) const PAGE_NUMBER_WIDTH: f32 = 64.0;
// Inter digits have no descenders. Center their ink within the same control height.
pub(super) const NUMBER_INSET: eframe::egui::Margin = eframe::egui::Margin {
    left: 6,
    right: 6,
    top: 4,
    bottom: 2,
};
pub(super) const COUNT_INSET: eframe::egui::Margin = eframe::egui::Margin {
    left: 0,
    right: 0,
    top: 1,
    bottom: -1,
};
pub(super) const INSERTION_WIDTH: f32 = 3.0;
pub(super) const SCROLL_EDGE: f32 = 32.0;
pub(super) const SCROLL_SPEED: f32 = 600.0;
