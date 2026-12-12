use super::*;
use crate::desktop::{MIN_WINDOW_SIZE, WINDOW_SIZE};
use egui_kittest::{Harness, kittest::Queryable};

fn menu_harness(size: [f32; 2], scale: f32, workspace: Workspace) -> Harness<'static, Workspace> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, workspace| {
                handle_menu(workspace, ui.ctx());
                super::super::draw(workspace, ui);
            },
            workspace,
        )
}

#[test]
fn the_duplex_checkbox_and_scan_menu_control_the_same_setting() {
    use scanna::DuplexBack::{AsScanned, Rotate180};
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.devices.push(device);
    workspace.scanner.reset_for_source(0);
    assert!(workspace.configure_feeder_series("duplex", 0, None));
    let mut view = menu_harness(MIN_WINDOW_SIZE, 1.5, workspace);
    view.run();
    view.get_by_label("Turn backs").click();
    view.run();
    assert_eq!(view.state().duplex_back(), Rotate180);
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    view.get_by_label_contains("Keep original backs").click();
    view.run();
    assert_eq!(view.state().duplex_back(), AsScanned);
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    view.get_by_label_contains("Turn backs 180°").click();
    view.run();
    assert_eq!(view.state().duplex_back(), Rotate180);
    assert!(view.state_mut().configure_feeder_series("adf", 0, None));
    view.run();
    assert_eq!(view.state().duplex_back(), AsScanned);
    assert!(view.query_by_label("Turn backs").is_none());
}

#[test]
fn the_tools_menu_opens_by_click_and_by_alt_in_both_layouts() {
    for size in [MIN_WINDOW_SIZE, WINDOW_SIZE] {
        let mut harness = menu_harness(size, 1., Workspace::empty());
        harness.run();
        harness.get_by_label("Tools").click();
        harness.run();
        harness.get_by_label_contains("Adjustments").click();
        harness.run();
        assert!(harness.state().edits.adjusting);
        harness.get_by_label("Color treatment");
        harness.key_press_modifiers(Modifiers::ALT, Key::T);
        harness.run();
        harness.get_by_label_contains("Tone curve");
        harness.key_press(Key::Escape);
        harness.run();
        harness.get_by_label("Tools");
        assert!(harness.query_by_label_contains("Tone curve").is_none());
        assert!(harness.state().edits.adjusting);
    }
}

#[test]
fn history_actions_announce_their_names_and_change_the_document() {
    let mut harness = Harness::builder()
        .with_size(MIN_WINDOW_SIZE)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, workspace| super::super::draw(workspace, ui),
            Workspace::empty(),
        );
    let ctx = harness.ctx.clone();
    harness.state_mut().receive_test_scan(&ctx);
    harness.run();
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(harness.state().document.pages().is_empty());
    harness.get_by_label("Redo").click();
    harness.run();
    assert_eq!(harness.state().document.pages().len(), 1);
}
