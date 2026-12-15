use super::*;
use crate::desktop::layout::{TITLE_HEIGHT, tests::tool_labels};
use egui_kittest::{Harness, kittest::Queryable};
use scanna::{Scanner, scanner};

fn setup() -> (Workspace, AreaDraft) {
    let mut workspace = Workspace::empty();
    let device = Scanner::sample();
    workspace.scanner.sources = scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    workspace.scanner.paper_format = PaperFormat::A4;
    workspace.scanner.use_regions(vec![[0., 0., 0.5, 1.]], 0);
    workspace.open_scan_area(&egui::Context::default());
    let draft = workspace.area_draft.take().unwrap();
    (workspace, draft)
}

fn harness() -> Harness<'static, (Workspace, AreaDraft, bool)> {
    let (workspace, draft) = setup();
    let margin = 2. * f32::from(theme::PADDING);
    Harness::builder()
        .with_size([AREA_SIZE[0] - margin, AREA_SIZE[1] - margin - TITLE_HEIGHT])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (workspace, draft, done)| {
                if !*done {
                    *done = draft.content(workspace, ui);
                }
            },
            (workspace, draft, false),
        )
}

#[test]
fn keyboard_changes_the_physical_rectangle_only_after_apply() {
    let mut view = harness();
    view.run();
    for _ in 0..4 {
        view.key_press(Key::ArrowDown);
        view.run();
    }
    view.get_by_label_contains("This area does not fit");
    let (focused, row) = view.state().1.list_focus.unwrap();
    assert_eq!(row, view.state().1.selected());
    assert_eq!(view.ctx.memory(|m| m.focused()), Some(focused));
    view.key_press(Key::Enter);
    view.run();
    assert!(!view.state().2);
    view.key_press_modifiers(Modifiers::ALT, Key::L);
    view.run();
    view.get_by_label("874 × 620 px at 150 DPI");
    assert_eq!(view.state().0.scanner.area, None);
    view.key_press(Key::Enter);
    view.run();
    let (workspace, _, done) = view.state_mut();
    assert!(*done);
    let expected = Some(ScanArea::from_paper(PaperFormat::A6).unwrap().transposed());
    let profile = workspace.scanner.profile();
    assert_eq!(profile.request.unwrap().area, expected);
    assert_eq!(profile.paper, PaperFormat::A4);
    assert_eq!(profile.regions, [[0., 0., 0.5, 1.]]);
    assert_eq!(workspace.scanner.request(true).unwrap().area, expected);
    assert!(workspace.scanner.begin_series());
    assert_eq!(
        workspace.series().unwrap().request().unwrap().area,
        expected
    );
    workspace.open_scan_area(&egui::Context::default());
    assert!(workspace.area_draft.is_none());
}

#[test]
fn pointer_edits_pixels_and_cancels_without_changing_the_source() {
    let mut view = harness();
    view.run();
    view.get_by_label("A6").click();
    view.run();
    view.get_by_label("Landscape").click();
    view.run();
    view.get_by_label("px").click();
    view.run();
    assert!(view.state().1.pixels);
    view.get_by_label("Width").click();
    view.run();
    view.key_press_modifiers(Modifiers::COMMAND, Key::A);
    view.run();
    view.get_by_label("Width").type_text("713");
    view.run();
    view.key_press(Key::Enter);
    view.run();
    assert!(!view.state().2);
    view.get_by_label("713 × 620 px at 150 DPI");
    assert_eq!(view.state().1.request.area.unwrap().height, 105.);
    view.get_by_label("mm").click();
    view.run();
    assert!(!view.state().1.pixels);
    assert_eq!(
        view.state().1.request.area_pixels().unwrap(),
        Some([0, 0, 713, 620])
    );
    view.get_by_label("Cancel").click();
    view.run();
    assert!(view.state().2);
    assert_eq!(view.state().0.scanner.area, None);
}

#[test]
fn stale_and_locked_drafts_cannot_replace_the_active_rectangle() {
    for case in 0..4 {
        let mut view = harness();
        view.run();
        view.get_by_label("Custom").click();
        view.run();
        let scanner = &mut view.state_mut().0.scanner;
        match case {
            0 => scanner.reset_for_source(1),
            1 => {
                scanner.area = Some(ScanArea {
                    width: 40.,
                    ..DEFAULT_SCAN_AREA
                })
            }
            2 => scanner.settings[0] = Some(300),
            _ => assert!(scanner.begin_series()),
        }
        let before = scanner.area;
        view.run();
        view.get_by_label_contains(if case == 3 {
            "Finish the current operation"
        } else {
            "The source or settings changed"
        });
        view.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        view.run();
        assert_eq!(view.state().0.scanner.area, before);
        assert!(!view.state().2);
    }
}

#[test]
fn the_entire_size_list_and_paired_fields_fit_at_each_supported_scale() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for height in [layout::MIN_TOOL_HEIGHT, AREA_SIZE[1]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let (mut workspace, mut draft) = setup();
                draft.select(4);
                let mut draw = |ui: &mut egui::Ui| assert!(!draft.content(&mut workspace, ui));
                let size = [AREA_SIZE[0], height];
                tool_labels(&context, scale, size, &mut draw);
                let labels = tool_labels(&context, scale, size, &mut draw);
                for label in [
                    "Full bed",
                    "A3",
                    "A4",
                    "A5",
                    "A6",
                    "US Letter",
                    "US Legal",
                    "Custom",
                    "Dimensions",
                    "mm",
                    "px",
                    "Apply",
                ] {
                    assert!(
                        labels.contains_key(label),
                        "{label} at {height} and {scale}: {:?}",
                        labels.keys()
                    );
                }
                for [left, right] in [
                    ["Width", "Height"],
                    ["Left offset", "Top offset"],
                    ["Portrait", "Landscape"],
                    ["Cancel", "Apply"],
                ] {
                    assert!(labels[left].right() < labels[right].left());
                    assert!((labels[left].center().y - labels[right].center().y).abs() <= 1.);
                }
                let message = labels["i"];
                crate::desktop::layout::tests::check_explanation(
                    &context,
                    scale,
                    size,
                    message,
                    "This area does not fit. Change its size, orientation or offsets.",
                    &mut draw,
                );
                assert!(message.top() > labels["Portrait"].bottom());
                assert!(message.bottom() < labels["Apply"].top());
            }
        }
    }
}

#[test]
fn edge_controls_preserve_manual_sizes_and_apply_to_the_next_series() {
    let mut view = harness();
    view.run();
    view.get_by_label("A6").click();
    view.run();
    view.get_by_label("Landscape").click();
    view.run();
    view.get_by_label("Maximum height").click();
    view.run();
    view.get_by_label("To bottom edge");
    view.get_by_label("874 × 820 px at 150 DPI");
    view.get_by_label("px").click();
    view.run();
    view.get_by_label("Maximum width").click();
    view.run();
    view.get_by_label("To right edge");
    view.get_by_label("1320 × 820 px at 150 DPI");
    view.key_press_modifiers(Modifiers::ALT, Key::W);
    view.run();
    view.get_by_label("874 × 820 px at 150 DPI");
    view.key_press_modifiers(Modifiers::ALT, Key::H);
    view.run();
    view.get_by_label("874 × 620 px at 150 DPI");
    let a6 = ScanArea::from_paper(PaperFormat::A6).unwrap().transposed();
    assert_eq!(view.state().1.request.area, Some(a6));
    view.key_press_modifiers(Modifiers::ALT, Key::H);
    view.run();
    view.get_by_label("Apply").click();
    view.run();
    let (workspace, _, done) = view.state_mut();
    let expected = Some(ScanArea {
        height: ScanArea::TO_EDGE,
        ..a6
    });
    assert!(*done);
    assert_eq!(workspace.scanner.profile().request.unwrap().area, expected);
    assert_eq!(workspace.scanner.request(true).unwrap().area, expected);
    workspace.open_scan_area(&egui::Context::default());
    *done = false;
    let (workspace, draft, _) = view.state_mut();
    *draft = workspace.area_draft.take().unwrap();
    view.run();
    view.get_by_label("Maximum height").click();
    view.run();
    view.get_by_label("874 × 620 px at 150 DPI");
    assert_eq!(view.state().1.request.area, Some(a6));
    view.get_by_label("Cancel").click();
    view.run();
    let (workspace, _, _) = view.state_mut();
    assert!(workspace.scanner.begin_series());
    assert_eq!(
        workspace.series().unwrap().request().unwrap().area,
        expected
    );
}

#[test]
fn each_open_end_keeps_its_label_visible_at_the_minimum_height() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let (mut workspace, mut draft) = setup();
            draft.request.area = Some(ScanArea::FULL);
            draft.custom = true;
            let mut draw = |ui: &mut egui::Ui| assert!(!draft.content(&mut workspace, ui));
            let size = [AREA_SIZE[0], layout::MIN_TOOL_HEIGHT];
            tool_labels(&context, scale, size, &mut draw);
            let labels = tool_labels(&context, scale, size, &mut draw);
            assert!(labels["To right edge"].right() < labels["To bottom edge"].left());
            assert!(labels["To bottom edge"].bottom() < labels["Top offset"].top());
            assert!(labels["1320 × 820 px at 150 DPI"].bottom() < labels["Apply"].top());
        }
    }
}
