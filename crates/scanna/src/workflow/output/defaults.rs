use super::OutputPlan;
use std::path::PathBuf;

pub(super) const RECOVERY_TEMPLATE: &str = "Recovered {counter:04}";

#[cfg(windows)]
pub(super) const REPARSE_POINT: u32 = 0x400;

impl Default for OutputPlan {
    fn default() -> Self {
        Self {
            directory: PathBuf::new(),
            template: "Scan {date} {counter}".into(),
            automatic: false,
        }
    }
}
