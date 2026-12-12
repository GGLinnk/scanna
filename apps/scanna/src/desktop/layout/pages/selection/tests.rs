use super::*;
use crate::desktop::layout::tests::tool_labels;
use scanna::Page;

fn document() -> Workspace {
    let mut workspace = Workspace::empty();
    let pages = ["North", "South", "East", "West", "Center"]
        .map(|name| Page::from_image(image::DynamicImage::new_rgb8(48, 36), name.into()).unwrap());
    workspace.document.append(pages.into());
    workspace.edits.marked = [1, 3].into();
    workspace
}

#[test]
fn the_page_count_and_actions_stay_aligned_during_validation() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let mut workspace = document();
            for (list, message) in [
                ("", "Separate page numbers and ranges with commas."),
                ("5, 1, 3-4, 3", "4 pages in document order"),
                ("2", "1 page in the selection"),
                ("3-1", "Start each range with the smaller page number"),
                ("1,6", "Choose page numbers from 1 to 5"),
                ("0", "Use whole page numbers starting at 1, like 1, 3-5"),
            ] {
                let mut value = list.to_owned();
                let mut draw =
                    |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut value));
                tool_labels(&context, scale, SELECTION_SIZE, &mut draw);
                let labels = tool_labels(&context, scale, SELECTION_SIZE, &mut draw);
                for name in ["Page numbers", "5 pages", "Select", "Cancel", message] {
                    assert!(
                        labels.contains_key(name),
                        "{name} is clipped at {scale}. Visible labels {labels:?}"
                    );
                }
                for [left, right] in [["Page numbers", "5 pages"], ["Select", "Cancel"]] {
                    assert!((labels[left].center().y - labels[right].center().y).abs() <= 1.);
                }
                assert!(labels[message].bottom() < labels["Select"].top());
                assert_eq!(workspace.edits.marked, [1, 3].into());
            }
        }
    }
}

#[test]
fn clicking_select_uses_the_current_document_and_preserves_marks_on_error() {
    let mut workspace = document();
    let context = egui::Context::default();
    theme::configure(&context);
    let mut value = "5, 1, 5".to_owned();
    let mut draw = |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut value));
    tool_labels(&context, 1., SELECTION_SIZE, &mut draw);
    let pos = tool_labels(&context, 1., SELECTION_SIZE, &mut draw)["Select"].center();
    workspace.document.select(4);
    workspace.document.remove();
    for valid in [false, true] {
        if valid {
            value = "4, 1, 4".into();
            let labels = tool_labels(&context, 1., SELECTION_SIZE, |ui| {
                assert!(!content(&mut workspace, ui, &mut value));
            });
            assert!(labels.contains_key("2 pages in document order"));
            assert!(labels["Select"].contains(pos));
        }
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
                    closed |= content(&mut workspace, ui, &mut value);
                })
                .drop_without_applying_deltas();
        }
        assert_eq!(closed, valid);
        if !valid {
            assert_eq!(workspace.edits.marked, [1, 3].into());
        }
    }
    assert_eq!(workspace.edits.marked, [0, 3].into());
    assert_eq!(workspace.document.selection(), Some(0));
    assert_eq!(
        workspace
            .output_selection()
            .map(Page::name)
            .collect::<Vec<_>>(),
        ["North", "West"]
    );
}
