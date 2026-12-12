use super::*;
use crate::desktop::layout::{MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH, tests::tool_labels};
use scanna::{Page, PrintQueue, Printer, QueueState};
use std::collections::BTreeMap;

fn labels(
    workspace: &mut Workspace,
    context: &egui::Context,
    scale: f32,
    size: [f32; 2],
) -> BTreeMap<String, egui::Rect> {
    tool_labels(context, scale, size, |ui| content(workspace, ui, true))
}

#[test]
fn the_queue_notice_preserves_all_controls_and_vertical_centers() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                let page =
                    Page::from_image(image::DynamicImage::new_rgb8(48, 36), "Test".into()).unwrap();
                workspace.document.append(vec![page]);
                workspace.printer.selection = Some("Test printer".into());
                workspace.printer.devices.push(PrintQueue {
                    printer: Printer {
                        name: "Test printer".into(),
                        is_default: true,
                    },
                    state: QueueState::OfflineMode,
                    jobs: Some(0),
                });
                labels(&mut workspace, &context, scale, size);
                let controls = labels(&mut workspace, &context, scale, size);
                for item in ["Offline mode  ·  0 jobs", "The job may wait in the queue."] {
                    assert!(controls.contains_key(item), "{item} is clipped at {scale}");
                }
                for row in [
                    &["Test printer", "Refresh"][..],
                    &["Pages", "All (1)", "Selection (0)", "Current page"],
                    &["Orientation", "Printer default"],
                    &["Copies", "1"],
                    &["1 page × 1 copy", "Close", "Queue job"],
                ] {
                    let center = controls[row[0]].center().y;
                    for item in row {
                        let bounds = controls
                            .get(*item)
                            .unwrap_or_else(|| panic!("{item} is clipped at {scale}"));
                        assert!(
                            (bounds.center().y - center).abs() <= 1.,
                            "{item} is misaligned at {scale}"
                        );
                    }
                }
                workspace.printer.devices[0].state = QueueState::Rejecting;
                workspace.printer.devices[0].jobs = None;
                let controls = labels(&mut workspace, &context, scale, size);
                assert!(controls.contains_key("Not accepting jobs"));
                assert!(!controls.contains_key("Queue job"));
                workspace.printer.selection = Some("Removed".into());
                let controls = labels(&mut workspace, &context, scale, size);
                assert!(
                    controls.contains_key("The previous printer is unavailable. Choose a printer.")
                );
                assert!(controls.contains_key("Select a printer"));
            }
        }
    }
}

#[test]
fn the_print_fields_and_inline_errors_fit_both_window_sizes() {
    use crate::desktop::workspace::PrintScope;

    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut w = Workspace::empty();
                let page =
                    Page::from_image(image::DynamicImage::new_luma8(8, 8), "Test".into()).unwrap();
                w.document.append(vec![page; 5]);
                w.document.assign_group(&[0, 3], "Café, Lyon");
                w.printer.selection = Some("Test printer".into());
                w.printer.devices.push(PrintQueue {
                    printer: Printer {
                        name: "Test printer".into(),
                        is_default: true,
                    },
                    state: QueueState::OfflineMode,
                    jobs: Some(0),
                });
                for (scope, value, label, total, error) in [
                    (
                        PrintScope::Range,
                        "1, 6",
                        "Page numbers",
                        "0 pages × 1 copy",
                        Some("Choose page numbers from 1 to 5"),
                    ),
                    (
                        PrintScope::Range,
                        "5, 1, 3-5",
                        "Page numbers",
                        "4 pages × 1 copy",
                        None,
                    ),
                    (
                        PrintScope::Group,
                        "Café, Lyon",
                        "Group name",
                        "2 pages × 1 copy",
                        None,
                    ),
                    (
                        PrintScope::Group,
                        "Missing",
                        "Group name",
                        "0 pages × 1 copy",
                        Some("Group unavailable. Choose another."),
                    ),
                ] {
                    w.printer.scope = scope;
                    w.printer.range = value.into();
                    w.printer.group = Some(value.into());
                    labels(&mut w, &context, scale, size);
                    let controls = labels(&mut w, &context, scale, size);
                    for item in ["Offline mode  ·  0 jobs", "The job may wait in the queue."]
                        .into_iter()
                        .chain(error)
                    {
                        assert!(controls.contains_key(item), "{item} is clipped at {scale}");
                    }
                    for row in [
                        &[
                            "Pages",
                            "All (5)",
                            "Selection (0)",
                            "Current page",
                            "Range",
                            "Group",
                        ][..],
                        &[label, value],
                        &["Orientation", "Printer default", "Copies", "1"],
                        &[total, "Close", "Queue job"],
                    ] {
                        for item in row {
                            let rect = controls.get(*item).unwrap_or_else(|| {
                                panic!(
                                    "{item} clipped for {value} at {scale}, {size:?} {controls:?}"
                                )
                            });
                            let offset = rect.center().y - controls[row[0]].center().y;
                            assert!(
                                offset.abs() <= 1.,
                                "{item} offset by {offset} for {value} at {scale}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_group_shortcut_and_arrows_leave_the_main_selection_alone() {
    use egui::{Event, Key, Modifiers, RawInput};
    let mut w = Workspace::empty();
    let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Test".into()).unwrap();
    w.document.append(vec![page; 4]);
    w.document.assign_group(&[0, 3], "Café");
    w.document.assign_group(&[1], "CAFÉ");
    w.document.select(0);
    w.edits.marked = [2, 3].into();
    let context = egui::Context::default();
    theme::configure(&context);
    for (modifiers, key, expected) in [
        (Modifiers::ALT, Key::G, "Café"),
        (Modifiers::NONE, Key::ArrowDown, "CAFÉ"),
        (Modifiers::NONE, Key::ArrowDown, "CAFÉ"),
        (Modifiers::NONE, Key::ArrowUp, "Café"),
    ] {
        for pressed in [true, false] {
            let input = RawInput {
                focused: true,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    WINDOW_SIZE.into(),
                )),
                events: vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            context
                .run_ui(input, |ui| content(&mut w, ui, true))
                .drop_without_applying_deltas();
        }
        assert_eq!(w.printer.group.as_deref(), Some(expected), "{key:?}");
        assert_eq!(w.document.selection(), Some(0));
        assert_eq!(w.edits.marked, [2, 3].into());
        assert!(!w.busy());
    }
}
