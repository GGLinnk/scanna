use super::*;
use crate::desktop::layout::tests::tool_labels;
use scanna::Page;

fn document() -> Workspace {
    let mut workspace = Workspace::empty();
    let pages = ["North", "South", "East", "West", "Center"]
        .map(|name| Page::from_image(image::DynamicImage::new_rgb8(48, 36), name.into()).unwrap());
    workspace.document.append(pages.into());
    workspace.document.assign_group(&[0], "Invoices");
    workspace.edits.marked = [1, 3].into();
    workspace
}

#[test]
fn the_group_label_positions_and_review_action_stay_readable() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let mut workspace = document();
            let mut target = workspace.capture_group().unwrap();
            for (name, message, changed) in [
                ("", "Enter a group name.", false),
                ("Invoices", "Add to the existing group.", false),
                ("Letters", "Create a group for these pages.", false),
                ("Letters", "Selection changed to 1-3", true),
            ] {
                workspace.edits.group_name = name.into();
                if changed {
                    workspace.edits.marked = [0, 1, 2].into();
                }
                let mut draw =
                    |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut target));
                tool_labels(&context, scale, GROUP_SIZE, &mut draw);
                let labels = tool_labels(&context, scale, GROUP_SIZE, &mut draw);
                let feedback = if changed {
                    assert!(!labels.contains_key(message));
                    "i"
                } else {
                    message
                };
                assert!(!labels.keys().any(|label| label.starts_with("Alt+")));
                for label in ["Group name", "Pages 2, 4", feedback, "Cancel", "Group"] {
                    assert!(
                        labels.contains_key(label),
                        "Missing {label} at {scale}. Visible labels {labels:?}"
                    );
                }
                for [left, right] in [["Group name", "Pages 2, 4"], ["Cancel", "Group"]] {
                    assert!((labels[left].center().y - labels[right].center().y).abs() <= 1.);
                    assert!(labels[left].right() < labels[right].left());
                }
                assert!(labels[feedback].bottom() < labels["Group"].top());
                assert_eq!(labels.contains_key("Use selection"), changed);
                assert_eq!(labels.contains_key("Existing groups"), !changed);
                if !changed {
                    let pick = labels["Existing groups"];
                    assert!((pick.center().y - labels["Group"].center().y).abs() <= 1.);
                    assert!(pick.right() + theme::SECTION_SPACE < labels["Cancel"].left());
                }
                if changed {
                    assert!(
                        (labels["Use selection"].center().y - labels["Group"].center().y).abs()
                            <= 1.
                    );
                    assert!(labels["Use selection"].right() < labels["Cancel"].left());
                }
            }
        }
    }
}

#[test]
fn picking_by_keyboard_or_pointer_only_fills_the_draft_until_confirmation() {
    use crate::desktop::layout::TITLE_HEIGHT;
    use egui::{Key, Modifiers};
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };

    for keyboard in [false, true] {
        let mut workspace = document();
        workspace.document.assign_group(&[2, 4], "Café, Lyon");
        let target = workspace.capture_group().unwrap();
        let margin = 2. * f32::from(theme::PADDING);
        let mut view = Harness::builder()
            .with_size([
                GROUP_SIZE[0] - margin,
                GROUP_SIZE[1] - margin - TITLE_HEIGHT,
            ])
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, (workspace, target, done)| {
                    if !*done {
                        *done = content(workspace, ui, target);
                    }
                },
                (workspace, target, false),
            );
        view.run();
        view.get_by_label("Group name").type_text("Draft");
        view.run();
        view.key_press_modifiers(Modifiers::ALT, Key::G);
        view.run();
        let trigger = view.get_by_label("Existing groups");
        assert_eq!(
            trigger.accesskit_node().data().keyboard_shortcut(),
            Some("Alt+G")
        );
        assert_eq!(trigger.accesskit_node().data().is_expanded(), Some(true));
        for (group, count) in [("Invoices", "1 page"), ("Café, Lyon", "2 pages")] {
            assert_eq!(
                view.get_by_label(group)
                    .accesskit_node()
                    .data()
                    .description(),
                Some(count)
            );
        }
        view.key_press(Key::Escape);
        view.run();
        assert_eq!(view.state().0.edits.group_name, "Draft");
        assert!(view.query_by_label("Invoices").is_none());
        if keyboard {
            view.key_press_modifiers(Modifiers::ALT, Key::G);
            view.run();
            assert!(view.get_by_label("Invoices").is_focused());
            view.key_press(Key::ArrowDown);
            view.run();
            assert!(view.get_by_label("Café, Lyon").is_focused());
            view.key_press(Key::Enter);
        } else {
            view.get_by_label("Existing groups").click();
            view.run();
            view.get_by_label("Café, Lyon").click();
        }
        view.run();
        assert!(!view.state().2);
        assert!(view.state().0.edits.history.is_empty());
        assert_eq!(view.state().0.edits.group_name, "Café, Lyon");
        view.get_by_label("Add to the existing group.");
        if keyboard {
            view.key_press(Key::Enter);
        } else {
            view.get_by_label("Group").click();
        }
        view.run();
        let (workspace, _, done) = view.state_mut();
        assert!(*done);
        assert_eq!(
            workspace.document.group_counts(),
            [("Invoices", 1), ("Café, Lyon", 4)]
        );
        assert_eq!(workspace.edits.history.len(), 1);
        workspace.undo(&egui::Context::default());
        assert_eq!(
            workspace.document.group_counts(),
            [("Invoices", 1), ("Café, Lyon", 2)]
        );
    }
}

fn click(
    context: &egui::Context,
    workspace: &mut Workspace,
    target: &mut GroupTarget,
    pos: egui::Pos2,
) -> bool {
    let mut closed = false;
    for pressed in [true, false] {
        let input = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        context
            .run_ui(input, |ui| {
                closed |= content(workspace, ui, target);
            })
            .drop_without_applying_deltas();
    }
    closed
}

#[test]
fn a_new_selection_requires_an_explicit_update_before_the_pointer_can_apply_it() {
    let context = egui::Context::default();
    theme::configure(&context);
    let mut workspace = document();
    let mut target = workspace.capture_group().unwrap();
    workspace.edits.group_name = "  Orders  ".into();
    workspace.edits.marked = [0, 2].into();
    let mut draw = |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut target));
    tool_labels(&context, 1., GROUP_SIZE, &mut draw);
    let labels = tool_labels(&context, 1., GROUP_SIZE, &mut draw);
    let submit = labels["Group"].center();
    assert!(!click(&context, &mut workspace, &mut target, submit));
    assert!(workspace.edits.history.is_empty());
    assert_eq!(workspace.document.groups(), ["Invoices"]);
    assert!(!click(
        &context,
        &mut workspace,
        &mut target,
        labels["Use selection"].center()
    ));
    assert_eq!(target.selection().to_string(), "1, 3");
    assert_eq!(workspace.edits.group_name, "  Orders  ");
    assert!(workspace.edits.history.is_empty());
    let labels = tool_labels(&context, 1., GROUP_SIZE, |ui| {
        assert!(!content(&mut workspace, ui, &mut target));
    });
    assert!(labels.contains_key("Pages 1, 3"));
    assert!(click(&context, &mut workspace, &mut target, submit));
    assert_eq!(workspace.edits.history.len(), 1);
    let names = workspace.document.collect_pages(Some("Orders"));
    assert_eq!(
        names.iter().map(Page::name).collect::<Vec<_>>(),
        ["North", "East"]
    );
    workspace.undo(&context);
    assert_eq!(workspace.document.groups(), ["Invoices"]);
    assert_eq!(workspace.document.collect_pages(Some("Invoices")).len(), 1);
}

#[test]
fn empty_identical_and_replaced_targets_leave_history_untouched() {
    let mut workspace = document();
    let target = workspace.capture_group().unwrap();
    assert!(!workspace.group_pages(&target, ""));
    workspace.document.assign_group(&[1, 3], "Other");
    assert!(!workspace.group_pages(&target, "Draft"));
    let target = workspace.capture_group().unwrap();
    assert!(!workspace.group_pages(&target, "Other"));
    workspace.document = Default::default();
    assert!(workspace.group_selection().is_none());
    workspace.edits.marked.clear();
    assert!(!workspace.group_pages(&target, "Draft"));
    assert!(workspace.edits.history.is_empty());
    assert!(!workspace.dirty);
}
