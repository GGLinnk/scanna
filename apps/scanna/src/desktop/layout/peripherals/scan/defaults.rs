pub(super) const SERIES_TIME_WIDTH: f32 = 72.;
pub(super) const CAPTURE_LIMIT_WIDTH: f32 = 60.;
pub(super) const MINIMUM_GROUP_WIDTH: f32 = 72.;
pub(super) const COMPACT_SOURCE_HEIGHT: f32 = 24.;
pub(super) const FULL_CONTROL_WIDTH: f32 = 168.;
pub(super) const COMPACT_COLOR_WIDTH: f32 = 115.;
pub(super) const COMPACT_ARROW_WIDTH: f32 = 12.;
pub(super) const PROFILE_WIDTH: f32 = 86.;
pub(super) const FEEDER_COLUMNS: usize = 3;
pub(super) const COMPACT_COLUMNS: usize = 2;
pub(super) const MAX_BATCH_COUNT: u32 = 99999;
pub(super) const DUPLEX_FACES: u32 = 2;
pub(super) const BUSY_INDICATOR: f32 = 14.;
pub(super) const EXISTING_GROUP_ROWS: f32 = 3.;
pub(super) const NEXT_GROUP_WINDOW: &str = "Group for next scans";
pub(super) const NEXT_GROUP_SIZE: [f32; 2] = [464., 224.];
pub(super) const FILE_GROUP_SIZE: [f32; 2] = [NEXT_GROUP_SIZE[0], 264.];

pub(super) const AREA_WINDOW: &str = "Scan area";
pub(super) const AREA_SIZE: [f32; 2] = [500., 430.];
pub(super) const AREA_ROOMY_HEIGHT: f32 = 280.;
pub(super) const AREA_LIST_WIDTH: f32 = 144.;
pub(super) const AREA_GUTTER: f32 = 20.;
pub(super) const SIZE_LABEL_WIDTH: f32 = 64.;
pub(super) const MILLIMETER_STEP: f64 = 0.1;
pub(super) const MAXIMUM_MM: f64 = 10_000.;
pub(super) const DEFAULT_SCAN_AREA: scanna::ScanArea = scanna::ScanArea {
    left: 0.,
    top: 0.,
    width: 100.,
    height: 75.,
};
