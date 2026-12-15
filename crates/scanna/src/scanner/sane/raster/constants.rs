//! [SANE frame formats and channel order](https://sane-project.gitlab.io/standard/environment.html#image-transmission).

pub(super) const GRAY: i32 = 0;
pub(super) const RGB: i32 = 1;
pub(super) const RED: i32 = 2;
pub(super) const GREEN: i32 = 3;
pub(super) const BLUE: i32 = 4;
pub(super) const RGB_CHANNELS: usize = 3;
pub(super) const GROWTH_FACTOR: usize = 2;
