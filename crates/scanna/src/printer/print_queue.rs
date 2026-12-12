use super::{Printer, QueueState};

/// A direct printer and its last known spooler state.
#[derive(Clone, Debug)]
pub struct PrintQueue {
    /// Queue name and default selection.
    pub printer: Printer,
    /// Most relevant reported condition at discovery time.
    pub state: QueueState,
    /// Number of jobs in the queue, when the platform reports it.
    pub jobs: Option<u32>,
}
