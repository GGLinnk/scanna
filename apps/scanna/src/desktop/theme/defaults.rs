//! Shared measurements in logical points and colors for both appearances.

use super::{Color32, Palette};

pub(super) const DARK: Palette = Palette {
    title: Color32::from_rgb(18, 25, 37),
    background: Color32::from_rgb(19, 27, 40),
    panel: Color32::from_rgb(27, 37, 52),
    surface: Color32::from_rgb(39, 53, 72),
    border: Color32::from_rgb(116, 139, 166),
    divider: Color32::from_rgb(51, 67, 87),
    text: Color32::from_rgb(232, 239, 249),
    muted: Color32::from_rgb(188, 206, 225),
    accent: Color32::from_rgb(132, 201, 255),
    accent_ink: Color32::from_rgb(9, 38, 67),
    error: Color32::from_rgb(255, 171, 159),
    success: Color32::from_rgb(142, 223, 185),
};

pub(super) const LIGHT: Palette = Palette {
    title: Color32::from_rgb(245, 248, 253),
    background: Color32::from_rgb(235, 240, 248),
    panel: Color32::from_rgb(255, 255, 255),
    surface: Color32::from_rgb(243, 246, 251),
    border: Color32::from_rgb(118, 134, 157),
    divider: Color32::from_rgb(213, 223, 236),
    text: Color32::from_rgb(21, 33, 50),
    muted: Color32::from_rgb(57, 78, 105),
    accent: Color32::from_rgb(14, 89, 161),
    accent_ink: Color32::from_rgb(255, 255, 255),
    error: Color32::from_rgb(172, 37, 32),
    success: Color32::from_rgb(9, 107, 70),
};

pub(in crate::desktop) const PADDING: i8 = 16;
pub(in crate::desktop) const CONTROL_HEIGHT: f32 = 36.0;
pub(in crate::desktop) const FIELD_HEIGHT: f32 = 30.0;
pub(in crate::desktop) const SECTION_SPACE: f32 = 8.0;
pub(in crate::desktop) const ITEM_SPACE: f32 = 6.0;
pub(super) const DISABLED_OPACITY: f32 = 0.72;
pub(super) const TOOL_DIVIDER_HEIGHT: f32 = 20.;
pub(super) const GROUP_PADDING: f32 = 12.;
pub(in crate::desktop) const CLOSE_HOVER: Color32 = Color32::from_rgb(181, 54, 71);
pub(in crate::desktop) const CLOSE_INK: Color32 = Color32::WHITE;
pub(super) const INFO_RADIUS: f32 = 10.;
pub(super) const RADIUS: u8 = 6;
pub(in crate::desktop) const MENU_LIST_WIDTH: f32 = 228.;
pub(in crate::desktop) const ACTION_PADDING: f32 = 4.0;
pub(super) const SLIDER_RAIL_HEIGHT: f32 = 4.;
pub(super) const INDICATOR_WEIGHT: f32 = 2.0;
pub(super) const CAPTION: f32 = 14.0;
pub(super) const READING: f32 = 15.0;
pub(super) const HEADING: f32 = 18.0;
pub(super) const SCROLL_REST_OPACITY: f32 = 0.55;
pub(super) const LINE_WEIGHT: f32 = 1.0;
pub(super) const SELECTED_DARK: Color32 = Color32::from_rgb(44, 73, 107);
pub(super) const SELECTED_LIGHT: Color32 = Color32::from_rgb(205, 228, 251);
pub(super) const HOVER_DARK: Color32 = Color32::from_rgb(49, 68, 91);
pub(super) const HOVER_LIGHT: Color32 = Color32::from_rgb(216, 232, 248);
pub(super) const REGULAR: &str = "Inter Regular";
pub(super) const MEDIUM: &str = "Inter Medium";
pub(super) const SEMIBOLD: &str = "Inter SemiBold";
