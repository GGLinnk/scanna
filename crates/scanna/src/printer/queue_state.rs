/// A condition reported by the system print service.
///
/// A queue can accept a job while its printer is stopped or disconnected.
/// Physical output requires separate confirmation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum QueueState {
    /// No reliable status was reported.
    #[default]
    Unknown,
    /// The scheduler is waiting for work.
    Idle,
    /// The scheduler or printer is busy.
    Processing,
    /// Processing has stopped.
    Stopped,
    /// The print service reports a disconnected printer.
    Offline,
    /// The queue is configured to spool jobs while offline.
    OfflineMode,
    /// A supply tray needs paper.
    PaperOut,
    /// Paper is jammed.
    PaperJam,
    /// The device reports an issue requiring attention.
    Attention,
    /// The queue refuses new jobs or is being removed.
    Rejecting,
}

impl QueueState {
    /// Returns a concise description for queue listings.
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Status unavailable",
            Self::Idle => "Idle",
            Self::Processing => "Processing",
            Self::Stopped => "Stopped",
            Self::Offline => "Offline",
            Self::OfflineMode => "Offline mode",
            Self::PaperOut => "Out of paper",
            Self::PaperJam => "Paper jam",
            Self::Attention => "Needs attention",
            Self::Rejecting => "Not accepting jobs",
        }
    }

    /// Indicates whether the queue explicitly refuses submission.
    pub fn rejects_jobs(self) -> bool {
        self == Self::Rejecting
    }

    /// Indicates a reported condition that can delay output after submission.
    pub fn delayed(self) -> bool {
        matches!(
            self,
            Self::Stopped
                | Self::Offline
                | Self::OfflineMode
                | Self::PaperOut
                | Self::PaperJam
                | Self::Attention
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_and_empty_printers_are_distinct_from_rejecting_queues() {
        for state in [
            QueueState::Offline,
            QueueState::OfflineMode,
            QueueState::Stopped,
            QueueState::PaperJam,
            QueueState::PaperOut,
            QueueState::Attention,
        ] {
            assert!(state.delayed());
            assert!(!state.rejects_jobs());
        }
        assert!(QueueState::Rejecting.rejects_jobs());
        assert!(!QueueState::Unknown.rejects_jobs());
        assert!(!QueueState::Unknown.delayed());
    }
}
