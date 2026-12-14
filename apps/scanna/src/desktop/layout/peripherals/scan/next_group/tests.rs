use super::*;
use crate::desktop::layout::{TITLE_HEIGHT, tests::tool_labels};
use egui::{Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};
use scanna::{Scanner, scanner};

fn series() -> Workspace {
    let mut workspace = Workspace::empty();
    let device = Scanner::sample();
    workspace.scanner.sources = scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    workspace.scanner.options.group = "First".into();
    workspace.scanner.options.interval_seconds = 60;
    assert!(workspace.scanner.begin_series());
    workspace.receive_test_scan(&egui::Context::default());
    workspace.scanner.begin_group_edit();
    workspace
}

fn harness() -> Harness<'static, (Workspace, String, bool)> {
    let mut workspace = series();
    let name = workspace.scanner.group_draft.take().unwrap();
    let margin = 2. * f32::from(theme::PADDING);
    let [width, height] = NEXT_GROUP_SIZE;
    Harness::builder()
        .with_size([width - margin, height - margin - TITLE_HEIGHT])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (workspace, draft, done)| {
                if !*done {
                    *done = content(workspace, ui, draft);
                }
            },
            (workspace, name, false),
        )
}

#[test]
fn enter_changes_only_the_next_group_and_leaves_the_countdown_paused() {
    let mut view = harness();
    view.run();
    view.get_by_label("Timer paused");
    view.key_press_modifiers(Modifiers::COMMAND, Key::A);
    view.run();
    view.get_by_label("Group name").type_text("  Été  ");
    view.run();
    view.key_press(Key::Enter);
    view.run();
    let (workspace, _, done) = view.state();
    assert!(*done);
    assert_eq!(workspace.series().unwrap().group(), GroupName::new("Été"));
    assert_eq!(workspace.scanner.options.group, "First");
    assert_eq!(workspace.document.pages()[0].group(), Some("First"));
    assert_eq!(workspace.series().unwrap().captures(), 1);
    assert!(workspace.scanner.timer_paused());
}

#[test]
fn picking_an_existing_group_does_not_commit_it_until_apply() {
    let mut view = harness();
    view.state_mut().0.document.assign_group(&[0], "Invoices");
    view.run();
    view.get_by_label("Existing groups").click();
    view.run();
    view.get_by_label("Invoices").click();
    view.run();
    assert_eq!(view.state().1, "Invoices");
    assert_eq!(view.state().0.series().unwrap().profile().group, "First");
    view.get_by_label("Apply").click();
    view.run();
    assert!(view.state().2);
    assert_eq!(view.state().0.series().unwrap().profile().group, "Invoices");
    assert!(view.state().0.scanner.timer_paused());
}

#[test]
fn the_group_menu_scrolls_to_the_last_entry_and_keeps_its_full_name() {
    let mut view = harness();
    let document = &mut view.state_mut().0.document;
    let page = document.pages()[0].clone();
    let name = "October expenses in Montréal ".repeat(5);
    for index in 1..10 {
        document.append(vec![page.clone()]);
        document.assign_group(&[index], &format!("Receipts {index}"));
    }
    document.assign_group(&[9], name.trim());
    view.run();
    view.get_by_label("Existing groups").click();
    view.run();
    view.get_by_label(name.trim()).scroll_to_me();
    view.run();
    view.get_by_label(name.trim()).click();
    view.run();
    assert_eq!(view.state().1, name.trim());
    assert!(!view.state().2);
}

#[test]
fn cancel_leaves_the_group_and_timer_intact() {
    let mut view = harness();
    view.run();
    view.get_by_label("Group name").type_text("discard");
    view.run();
    view.get_by_label("Cancel").click();
    view.run();
    assert!(view.state().2);
    assert_eq!(view.state().0.series().unwrap().profile().group, "First");
    assert!(view.state().0.scanner.timer_paused());
}

#[test]
fn the_draft_expires_at_the_end_of_its_series() {
    let mut workspace = series();
    workspace.scanner.group_draft = Some("Never applied".into());
    let ctx = egui::Context::default();
    workspace.scanner.toggle_timer(&ctx);
    assert!(workspace.scanner.timer_paused());
    workspace.end_series(&ctx);
    assert!(workspace.scanner.group_draft.is_none());
    assert!(workspace.scanner.begin_series());
    assert_eq!(workspace.series().unwrap().profile().group, "First");
}

#[test]
fn group_controls_stay_aligned_in_both_themes_at_fractional_scale() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let mut workspace = series();
            let mut name = "October receipts".to_owned();
            let mut draw = |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut name));
            tool_labels(&context, scale, NEXT_GROUP_SIZE, &mut draw);
            let labels = tool_labels(&context, scale, NEXT_GROUP_SIZE, &mut draw);
            for [left, right] in [
                ["Group name", "Timer paused"],
                ["Existing groups", "Cancel"],
                ["Cancel", "Apply"],
            ] {
                assert!((labels[left].center().y - labels[right].center().y).abs() <= 1.);
                assert!(labels[left].right() < labels[right].left());
            }
            let hint = labels["Pages already scanned will keep their groups."];
            assert!(hint.top() > labels["October receipts"].bottom());
            assert!(hint.bottom() < labels["Existing groups"].top());
        }
    }
}
