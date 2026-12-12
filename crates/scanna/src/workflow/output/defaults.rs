use super::OutputPlan;
use std::path::PathBuf;

pub(super) const RECOVERY_TEMPLATE: &str = "Recovered {counter:04}";

impl Default for OutputPlan {
    fn default() -> Self {
        Self {
            directory: PathBuf::new(),
            template: "Scan {date} {counter}".into(),
            automatic: false,
        }
    }
}
