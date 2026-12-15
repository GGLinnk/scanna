use super::*;

#[test]
fn invalid_and_unchanged_placements_are_inert() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    for _ in 0..3 {
        workspace.receive_test_scan(&ctx);
    }
    let initial = workspace.edits.history.len();
    workspace.select_indices([0, 1].into(), &ctx);
    let mut draft = MoveDraft::capture(&workspace).unwrap();
    for value in ["", "0", "1", "2", "3", "4", "1-3", "3.5", "+1"] {
        draft.number = value.to_owned();
        assert!(draft.preview().is_err());
    }
    draft.number = "3".into();
    draft.side = Side::After;
    assert_eq!(draft.preview().unwrap().1.to_string(), "2-3");
    assert_eq!(workspace.edits.history.len(), initial);
}

fn document(ctx: &egui::Context) -> Workspace {
    let mut workspace = Workspace::empty();
    let pages = ["North", "South", "East", "West", "Center"]
        .map(|name| Page::from_image(image::DynamicImage::new_rgb8(48, 36), name.into()).unwrap());
    workspace.document.append(pages.into());
    workspace.select_indices([0, 2].into(), ctx);
    workspace
}

#[test]
fn the_destination_and_feedback_remain_readable_in_both_themes() {
    use crate::desktop::layout::tests::tool_labels;
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let mut workspace = document(&context);
            let mut draft = MoveDraft::capture(&workspace).unwrap();
            for (value, message) in [
                ("", "Choose a page outside the selection."),
                ("3", "Choose a page outside the selection."),
                ("6", "That page is outside the document."),
                ("4", "New positions  2-3"),
                ("4", "The document or selection changed."),
            ] {
                draft.number = value.to_owned();
                let changed = message.starts_with("The document");
                if changed {
                    workspace.document.reorder(3, 4);
                }
                let mut draw =
                    |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut draft));
                tool_labels(&context, scale, MOVE_SIZE, &mut draw);
                let labels = tool_labels(&context, scale, MOVE_SIZE, &mut draw);
                let feedback = if value.is_empty() || message.starts_with("New positions") {
                    message
                } else {
                    assert!(!labels.contains_key(message));
                    "i"
                };
                assert!(!labels.keys().any(|label| label.starts_with("Alt+")));
                for name in [
                    "Destination page",
                    "Selected  1, 3",
                    "Before",
                    "After",
                    "of 5",
                    feedback,
                    "Move",
                    "Cancel",
                ] {
                    assert!(
                        labels.contains_key(name),
                        "Missing {name} at {scale}. Visible labels {labels:?}"
                    );
                }
                for [left, right] in [
                    ["Destination page", "Selected  1, 3"],
                    ["Before", "After"],
                    ["After", "of 5"],
                    ["Cancel", "Move"],
                ] {
                    assert!(
                        (labels[left].center().y - labels[right].center().y).abs() <= 1.,
                        "{left} and {right} {labels:?}"
                    );
                    assert!(labels[left].right() < labels[right].left());
                }
                let entry = if value.is_empty() {
                    "Page number"
                } else {
                    value
                };
                assert!(
                    (labels["Before"].center().y - labels[entry].center().y).abs() <= 1.,
                    "{entry} at {scale} {labels:?}"
                );
                assert!(labels["After"].right() + theme::SECTION_SPACE < labels[entry].left());
                assert!(labels[entry].right() < labels["of 5"].left());
                assert!(labels[feedback].top() > labels["Before"].bottom());
                assert!(labels[feedback].bottom() < labels["Move"].top());
                assert_eq!(labels.contains_key("Use current"), changed);
                if changed {
                    assert!(labels["Use current"].right() < labels["Cancel"].left());
                }
            }
        }
    }
}

fn click(
    ctx: &egui::Context,
    workspace: &mut Workspace,
    draft: &mut MoveDraft,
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
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            closed |= content(workspace, ui, draft);
        })
        .drop_without_applying_deltas();
    }
    closed
}

#[test]
fn reordered_destinations_require_review_before_a_click_can_move_pages() {
    use crate::desktop::layout::tests::tool_labels;
    let ctx = egui::Context::default();
    theme::configure(&ctx);
    let mut workspace = document(&ctx);
    let mut draft = MoveDraft::capture(&workspace).unwrap();
    draft.number = "4".into();
    workspace.document.reorder(3, 4);
    assert!(!draft.matches(&workspace));
    let mut draw = |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut draft));
    tool_labels(&ctx, 1., MOVE_SIZE, &mut draw);
    let labels = tool_labels(&ctx, 1., MOVE_SIZE, &mut draw);
    let submit = labels["Move"].center();
    assert!(!click(&ctx, &mut workspace, &mut draft, submit));
    assert!(!click(
        &ctx,
        &mut workspace,
        &mut draft,
        labels["Use current"].center()
    ));
    assert!(draft.number.is_empty());
    assert!(draft.matches(&workspace));
    assert!(workspace.edits.history.is_empty());
    draft.number = "4".into();
    let labels = tool_labels(&ctx, 1., MOVE_SIZE, |ui| {
        assert!(!content(&mut workspace, ui, &mut draft))
    });
    assert!(!click(
        &ctx,
        &mut workspace,
        &mut draft,
        labels["After"].center()
    ));
    assert_eq!(draft.preview().unwrap().1.to_string(), "3-4");
    assert!(click(&ctx, &mut workspace, &mut draft, submit));
    assert_eq!(workspace.edits.marked, [2, 3].into());
    assert_eq!(workspace.edits.history.len(), 1);
    assert_eq!(
        workspace
            .document
            .pages()
            .iter()
            .map(Page::name)
            .collect::<Vec<_>>(),
        ["South", "Center", "North", "East", "West"]
    );
    workspace.undo(&ctx);
    assert!(draft.matches(&workspace));
    workspace.edits.marked = [1, 2].into();
    assert!(!draft.matches(&workspace));
}
