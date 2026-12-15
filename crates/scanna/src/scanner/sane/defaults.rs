use super::SanePageLimit;
use std::num::NonZeroU32;

pub(super) const MEBIBYTE: u64 = 1024 * 1024;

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
