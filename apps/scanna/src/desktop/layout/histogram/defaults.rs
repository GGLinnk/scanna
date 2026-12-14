//! Histogram window dimensions and keyboard increments in native sample units.

use crate::desktop::theme;

pub(super) const TITLE: &str = "Histogram";
pub(super) const SIZE: [f32; 2] = [632., 460.];
pub(super) const AXIS_HEIGHT: f32 = 26.;
pub(super) const STATS_HEIGHT: f32 = 54.;
pub(super) const READOUT_HEIGHT: f32 = theme::CONTROL_HEIGHT;
pub(super) const COLUMN_MARKER: f32 = 5.;
pub(super) const LEVEL_WIDTH: f32 = 74.;
pub(super) const KEYBOARD_PAGES: usize = 16;
pub(super) const PERCENT: f64 = 100.;
pub(super) const MIN_PERCENTAGE: f64 = 0.01;
pub(super) const FOOTER_GAPS: f32 = 3.;
pub(super) const FOCUS_WIDTH: f32 = 2.;
