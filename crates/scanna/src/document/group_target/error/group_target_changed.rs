/// The selection or at least one original page view changed during a group edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("The selected pages changed")]
pub struct GroupTargetChanged;
