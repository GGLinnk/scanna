pub(super) const BYTE_MAX: i32 = u8::MAX as i32;
pub(super) const WORD_UNIT: i32 = u16::MAX as i32 / BYTE_MAX;
pub(super) const PERCENT: i32 = 100;
pub(super) const AUTO_TAIL: usize = 200;
pub(super) const WHITE_TAIL: usize = 100;
pub(super) const LUMA_WEIGHTS: [i32; 3] = [54, 183, 19];
pub(super) const LUMA_SCALE: i32 = 256;
pub(super) const HUE_LUMA: [f64; 3] = [0.213, 0.715, 0.072];
pub(super) const HUE_GREEN: [f64; 3] = [0.143, 0.140, -0.283];

pub(super) const DUST_LIGHT: i32 = 140;
pub(super) const DUST_MEDIUM: i32 = 96;
pub(super) const DUST_HEAVY: i32 = 48;
pub(super) const FULL_WEIGHT: i32 = 4;
pub(super) const MEDIAN_INDEX: usize = 4;
pub(super) const SEPIA: [f32; 3] = [255., 224., 174.];
pub(super) const BLUE: [f32; 3] = [170., 215., 255.];
pub(super) const TINT_WEIGHTS: [f32; 3] = [0.2126, 0.7152, 0.0722];
