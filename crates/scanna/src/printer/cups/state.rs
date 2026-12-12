use crate::printer::QueueState;

pub(super) fn condition(
    accepting: Option<&str>,
    state: Option<&str>,
    reasons: Option<&str>,
) -> QueueState {
    if accepting == Some("false") {
        return QueueState::Rejecting;
    }
    let reasons = reasons.unwrap_or_default().split(',').map(|value| {
        let reason = value.trim();
        ["-report", "-warning", "-error"]
            .iter()
            .find_map(|suffix| reason.strip_suffix(suffix))
            .unwrap_or(reason)
    });
    let has = |needle| reasons.clone().any(|reason| reason == needle);
    if has("offline") || has("disconnected") {
        return QueueState::Offline;
    }
    if has("media-jam") {
        return QueueState::PaperJam;
    }
    if has("media-empty") || has("media-needed") || has("media-tray-empty") {
        return QueueState::PaperOut;
    }
    if [
        "door-open",
        "cover-open",
        "toner-empty",
        "output-area-full",
        "marker-supply-empty",
    ]
    .iter()
    .any(|reason| has(reason))
    {
        return QueueState::Attention;
    }
    if has("paused") || has("shutdown") {
        return QueueState::Stopped;
    }
    match state {
        Some("3") => QueueState::Idle,
        Some("4") => QueueState::Processing,
        Some("5") => QueueState::Stopped,
        _ => QueueState::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepting_and_stopped_are_independent() {
        assert_eq!(
            condition(Some("true"), Some("5"), None),
            QueueState::Stopped
        );
        assert!(condition(Some("false"), Some("3"), Some("none")).rejects_jobs());
        assert_eq!(condition(None, None, None), QueueState::Unknown);
        assert_eq!(
            condition(None, Some("4"), Some("none")),
            QueueState::Processing
        );
    }

    #[test]
    fn parse_reason_severity_and_multiple_conditions() {
        for (reasons, expected) in [
            ("paused,media-jam-error", QueueState::PaperJam),
            (
                "toner-low-warning,media-tray-empty-error",
                QueueState::PaperOut,
            ),
            ("offline-report", QueueState::Offline),
            ("cover-open-error", QueueState::Attention),
            ("offline-other", QueueState::Idle),
        ] {
            assert_eq!(condition(Some("true"), Some("3"), Some(reasons)), expected);
        }
    }
}
