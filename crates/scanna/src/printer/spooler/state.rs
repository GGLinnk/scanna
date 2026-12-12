use crate::printer::QueueState;
use windows::Win32::Graphics::Printing::{
    PRINTER_ATTRIBUTE_WORK_OFFLINE, PRINTER_STATUS_BUSY, PRINTER_STATUS_DOOR_OPEN,
    PRINTER_STATUS_ERROR, PRINTER_STATUS_MANUAL_FEED, PRINTER_STATUS_NO_TONER,
    PRINTER_STATUS_NOT_AVAILABLE, PRINTER_STATUS_OFFLINE, PRINTER_STATUS_OUTPUT_BIN_FULL,
    PRINTER_STATUS_PAPER_JAM, PRINTER_STATUS_PAPER_OUT, PRINTER_STATUS_PAPER_PROBLEM,
    PRINTER_STATUS_PAUSED, PRINTER_STATUS_PENDING_DELETION, PRINTER_STATUS_PRINTING,
    PRINTER_STATUS_PROCESSING, PRINTER_STATUS_SERVER_OFFLINE, PRINTER_STATUS_USER_INTERVENTION,
};

pub(super) fn condition(status: u32, attributes: u32) -> QueueState {
    // A disconnected USB queue can have zero status bits and the work-offline attribute.
    if status & PRINTER_STATUS_PENDING_DELETION != 0 {
        QueueState::Rejecting
    } else if status & (PRINTER_STATUS_OFFLINE | PRINTER_STATUS_SERVER_OFFLINE) != 0 {
        QueueState::Offline
    } else if attributes & PRINTER_ATTRIBUTE_WORK_OFFLINE != 0 {
        QueueState::OfflineMode
    } else if status & PRINTER_STATUS_PAPER_JAM != 0 {
        QueueState::PaperJam
    } else if status & PRINTER_STATUS_PAPER_OUT != 0 {
        QueueState::PaperOut
    } else if status & PRINTER_STATUS_PAUSED != 0 {
        QueueState::Stopped
    } else if status
        & (PRINTER_STATUS_NOT_AVAILABLE
            | PRINTER_STATUS_ERROR
            | PRINTER_STATUS_DOOR_OPEN
            | PRINTER_STATUS_NO_TONER
            | PRINTER_STATUS_OUTPUT_BIN_FULL
            | PRINTER_STATUS_MANUAL_FEED
            | PRINTER_STATUS_USER_INTERVENTION
            | PRINTER_STATUS_PAPER_PROBLEM)
        != 0
    {
        QueueState::Attention
    } else if status & (PRINTER_STATUS_BUSY | PRINTER_STATUS_PRINTING | PRINTER_STATUS_PROCESSING)
        != 0
    {
        QueueState::Processing
    } else {
        QueueState::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_mode_survives_a_zero_status_and_never_masks_queue_removal() {
        assert_eq!(condition(0, 0), QueueState::Unknown);
        assert_eq!(
            condition(0, PRINTER_ATTRIBUTE_WORK_OFFLINE),
            QueueState::OfflineMode
        );
        assert_eq!(
            condition(PRINTER_STATUS_OFFLINE, PRINTER_ATTRIBUTE_WORK_OFFLINE),
            QueueState::Offline
        );
        assert!(
            condition(
                PRINTER_STATUS_PENDING_DELETION,
                PRINTER_ATTRIBUTE_WORK_OFFLINE
            )
            .rejects_jobs()
        );
    }

    #[test]
    fn a_physical_problem_takes_precedence_over_printing() {
        let flags = PRINTER_STATUS_PRINTING | PRINTER_STATUS_ERROR;
        assert_eq!(
            condition(flags | PRINTER_STATUS_PAPER_JAM, 0),
            QueueState::PaperJam
        );
        assert_eq!(
            condition(flags | PRINTER_STATUS_PAPER_OUT, 0),
            QueueState::PaperOut
        );
        assert_eq!(
            condition(flags | PRINTER_STATUS_DOOR_OPEN, 0),
            QueueState::Attention
        );
    }
}
