use super::*;
use crate::desktop::layout::{
    MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH,
    tests::{check_explanation, tool_labels},
};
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
                let state = "Offline mode  ·  0 jobs  ·  The job may wait in the queue.";
                assert!(
                    controls.contains_key(state),
                    "{state} at {scale} in {size:?}"
                );
                let orientation = controls["Orientation"];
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
                assert_eq!(orientation, controls["Orientation"]);
                check_explanation(
                    &context,
                    scale,
                    size,
                    controls["i"],
                    "Not accepting jobs",
                    |ui| content(&mut workspace, ui, true),
                );
                assert!(!controls.contains_key("Queue job"));
                workspace.printer.selection = Some("Removed".into());
                let controls = labels(&mut workspace, &context, scale, size);
                assert_eq!(orientation, controls["Orientation"]);
                check_explanation(
                    &context,
                    scale,
                    size,
                    controls["i"],
                    "The previous printer is unavailable. Choose a printer.",
                    |ui| content(&mut workspace, ui, true),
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
                    let state = "Offline mode  ·  0 jobs  ·  The job may wait in the queue.";
                    assert!(
                        controls.contains_key(state),
                        "{state} at {scale} in {size:?}"
                    );
                    if let Some(message) = error {
                        assert!(!controls.contains_key(message));
                        check_explanation(&context, scale, size, controls["i"], message, |ui| {
                            content(&mut w, ui, true)
                        });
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

#[test]
fn same_size_selections_replace_the_picture_and_keep_the_source_numbers_visible() {
    use crate::desktop::workspace::PrintScope;
    use std::time::{Duration, Instant};

    let context = egui::Context::default();
    theme::configure(&context);
    let mut w = Workspace::empty();
    let pages = (0..4)
        .map(|_| Page::from_image(image::DynamicImage::new_luma8(8, 8), "Test".into()).unwrap())
        .collect();
    w.document.append(pages);
    w.printer.visible = true;
    w.printer.scope = PrintScope::Selection;
    w.edits.marked = [0, 2].into();
    let draw = |w: &mut Workspace| labels(w, &context, 1.5, WINDOW_SIZE);
    let wait = |w: &mut Workspace| {
        let start = Instant::now();
        while !w.print_preview_ready() {
            assert!(start.elapsed() < Duration::from_secs(8));
            draw(w);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    wait(&mut w);
    let original = w.print_preview_page().unwrap().page.clone();
    let controls = draw(&mut w);
    for text in ["Marked pages", "1, 3", "Page 1", "1 of 2"] {
        assert!(controls.contains_key(text), "{text}");
    }
    w.printer.viewer.index = 1;
    draw(&mut w);
    w.edits.marked = [1, 3].into();
    let changed = draw(&mut w);
    for text in ["2, 4", "Page 2", "1 of 2"] {
        assert!(changed.contains_key(text), "{text}");
    }
    wait(&mut w);
    assert_eq!(w.print_preview_page().unwrap().source.index(), 1);
    assert!(!w.printer.viewer.ready(&original));
    w.edits.marked.clear();
    let empty = draw(&mut w);
    check_explanation(
        &context,
        1.5,
        WINDOW_SIZE,
        empty["i"],
        "Mark pages in the main window.",
        |ui| content(&mut w, ui, true),
    );
    assert!(empty.contains_key("0 pages × 1 copy"));
    assert!(!empty.contains_key("1 of 2"));
    assert!(!w.print_preview_ready() && w.print_preview_page().is_none());
    assert_eq!(w.print_page_count(), Some(0));
}

#[test]
fn a_narrow_preview_tracks_both_book_areas_and_refuses_an_empty_shortcut() {
    use egui::{Event, Key, Modifiers};
    let context = egui::Context::default();
    theme::configure(&context);
    let mut w = Workspace::empty();
    let mut page = Page::from_image(image::DynamicImage::new_luma8(18, 12), "Book".into()).unwrap();
    page.set_areas(&Page::BOOK_SPREAD, scanna::AreaIndex(1))
        .unwrap();
    w.document.append(vec![page]);
    w.printer.visible = true;
    let key = |w: &mut Workspace, key| {
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::ALT,
                }],
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(468., 300.),
                )),
                ..Default::default()
            };
            context
                .run_ui(input, |ui| content(w, ui, true))
                .drop_without_applying_deltas();
        }
    };
    key(&mut w, Key::V);
    assert!(w.printer.viewer.preview_only);
    assert_eq!(w.print_page_count(), Some(2));
    for (arrow, expected) in [
        (Key::ArrowLeft, 0),
        (Key::ArrowRight, 1),
        (Key::ArrowRight, 1),
        (Key::ArrowLeft, 0),
    ] {
        key(&mut w, arrow);
        assert_eq!(w.print_preview_page().unwrap().area.unwrap().0, expected);
    }
    key(&mut w, Key::S);
    assert!(!w.printer.viewer.preview_only);
    assert_eq!(w.print_page_count(), Some(0));
    key(&mut w, Key::A);
    assert_eq!(w.print_page_count(), Some(2));
    key(&mut w, Key::G);
    assert_eq!(w.print_page_count(), Some(0));
    assert!(w.worker.is_none());
}
