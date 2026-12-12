pub(in crate::cli) enum Completion {
    Complete,
    Stopped,
    Failed(anyhow::Error),
}
