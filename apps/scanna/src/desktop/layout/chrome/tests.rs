use super::*;
use crate::desktop::layout::{MIN_TOOL_WIDTH, tests::tool_labels};

#[test]
fn an_open_report_keeps_its_context_until_another_report_is_requested() {
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    workspace.status = Status::failure(
        "First error",
        &scanna::DocumentError::RecognitionUnavailable,
    );
    open_details(&mut workspace, &context);
    workspace.status = Status::message("Rotated one page");
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "First error"
    );
    open_details(&mut workspace, &context);
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "First error"
    );
    workspace.status = Status::failure("Second error", &scanna::DocumentError::InvalidDestination);
    assert_eq!(
        workspace.operation_details.as_ref().unwrap().text,
        "First error"
    );
    open_details(&mut workspace, &context);
    let shown = workspace.operation_details.as_ref().unwrap();
    assert_eq!(shown.text, "Second error");
    assert_eq!(shown.details, workspace.status.details);
}

#[test]
fn instructions_precede_wrapped_diagnostics_at_every_scale() {
    check_report(&Status {
        text: "Export failed. 2 pages still open.".into(),
        guidance: "Check the selected folder and file permissions.",
        details: vec![format!("{}.png", "WideFilename".repeat(10))],
        success: false,
    });
}

#[test]
fn scan_recovery_instructions_fit_both_window_sizes() {
    for (issue, sides, hint) in [
        (
            scanna::ScannerError::Interrupted,
            Some(false),
            "first missing sheet",
        ),
        (
            scanna::ScannerError::Interrupted,
            Some(true),
            "front and back",
        ),
        (
            scanna::ScannerError::IncompleteDuplex,
            None,
            "front and back",
        ),
    ] {
        for total in [None, Some(127)] {
            let report = Status::scan_failure(&issue, 2, sides, total);
            assert!(report.guidance.contains(hint));
            assert!(report.text.contains("Kept 2 pages"));
            assert!(!report.success);
            check_report(&report);
        }
    }
}

fn check_report(report: &Status) {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(theme);
            theme::configure(&context);
            for size in [DETAILS_SIZE, [MIN_TOOL_WIDTH, DETAILS_SIZE[1]]] {
                let draw = |ui: &mut egui::Ui| details(ui, report);
                tool_labels(&context, scale, size, draw);
                let labels = tool_labels(&context, scale, size, draw);
                let names = [
                    report.text.as_str(),
                    report.guidance,
                    "Technical details",
                    report.details[0].as_str(),
                ];
                for key in names {
                    assert!(
                        labels.contains_key(key),
                        "{key} clipped at {scale} in {size:?}. Visible labels {labels:?}"
                    );
                }
                for pair in names.windows(2) {
                    assert!(labels[pair[0]].bottom() < labels[pair[1]].top());
                }
            }
        }
    }
}
