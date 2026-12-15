use super::SanePageLimit;
use std::num::NonZeroU32;

pub(super) const INITIALIZE: &str = "initialize scanner access";
pub(super) const DISCOVER: &str = "list scanners";
pub(super) const OPEN: &str = "open the selected scanner";
pub(super) const READ_OPTION: &str = "read a scanner option";
pub(super) const SET_OPTION: &str = "set a scanner option";

impl SanePageLimit {
    /// Allow up to 512 MiB of input and 512 MiB of decoded pixels per side.
    pub const DEFAULT: Self = Self {
        mebibytes: NonZeroU32::new(512).unwrap(),
    };
}

impl Default for SanePageLimit {
    fn default() -> Self {
        Self::DEFAULT
    }
}
