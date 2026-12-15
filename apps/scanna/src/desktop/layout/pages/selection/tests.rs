use super::*;
use crate::desktop::layout::tests::tool_labels;
use egui_kittest::{Harness, kittest::Queryable};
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
                let feedback = if matches!(list, "3-1" | "1,6" | "0") {
                    assert!(!labels.contains_key(message));
                    crate::desktop::layout::tests::check_explanation(
                        &context,
                        scale,
                        SELECTION_SIZE,
                        labels["i"],
                        message,
                        &mut draw,
                    );
                    "i"
                } else {
                    message
                };
                for name in [
                    "Page numbers",
                    "5 pages",
                    "Select",
                    "Cancel",
                    "Sides",
                    "All",
                    "Fronts",
                    "Backs",
                    feedback,
                ] {
                    assert!(
                        labels.contains_key(name),
                        "{name} is clipped at {scale}. Visible labels {labels:?}"
                    );
                }
                for [left, right] in [
                    ["Page numbers", "5 pages"],
                    ["Select", "Cancel"],
                    ["Sides", "All"],
                    ["All", "Fronts"],
                    ["Fronts", "Backs"],
                ] {
                    assert!((labels[left].center().y - labels[right].center().y).abs() <= 1.);
                }
                assert!(labels[feedback].bottom() < labels["Select"].top());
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

fn selection_harness(value: &str) -> Harness<'static, (Workspace, String, bool)> {
    let margin = 2. * f32::from(theme::PADDING);
    Harness::builder()
        .with_size([
            SELECTION_SIZE[0] - margin,
            SELECTION_SIZE[1] - margin - layout::TITLE_HEIGHT,
        ])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (workspace, value, closed)| {
                if !*closed {
                    *closed = content(workspace, ui, value);
                }
            },
            (document(), value.to_owned(), false),
        )
}

#[test]
fn empty_side_matches_and_bad_ranges_keep_the_marks_until_enter_succeeds() {
    let mut view = selection_harness("2");
    view.run();
    view.get_by_label("Backs").click();
    view.run();
    view.get_by_label("No matching sides in this selection.");
    view.get_by_label("Pair and select").click();
    view.run();
    assert!(!view.state().2);
    assert_eq!(view.state().0.edits.marked, [1, 3].into());
    view.state_mut().1 = "2-6".into();
    view.key_press_modifiers(Modifiers::ALT, Key::B);
    view.run();
    view.key_press(Key::Enter);
    view.run();
    view.get_by_label("Choose page numbers from 1 to 5");
    assert!(!view.state().2);
    assert_eq!(view.state().0.edits.marked, [1, 3].into());
    view.state_mut().1 = "2-5".into();
    view.run();
    view.get_by_label("2 backs");
    view.get_by_label("Pages 3, 5");
    view.get_by_label("This records sides in page order, starting with a front.");
    view.key_press(Key::Enter);
    view.run();
    assert!(view.state().2);
    assert_eq!(view.state().0.edits.marked, [2, 4].into());
    let workspace = &mut view.state_mut().0;
    assert_eq!(
        workspace.status.text,
        "Recorded sheet sides. Selected 2 backs."
    );
    assert_eq!(workspace.document.pages()[0].sheet_side(), None);
    assert_eq!(
        workspace.document.pages()[2].sheet_side(),
        Some(SheetSide::Back)
    );
    assert_eq!(
        workspace.document.pages()[4].sheet_side(),
        Some(SheetSide::Back)
    );
    let ctx = egui::Context::default();
    let original = workspace.document.clone();
    workspace.rotate_selected_backs(&ctx);
    for (index, page) in workspace.document.pages().iter().enumerate() {
        assert_eq!(
            page.same_view(&original.pages()[index]),
            !matches!(index, 2 | 4)
        );
    }
    workspace.undo(&ctx);
    workspace.undo(&ctx);
    assert!(
        workspace
            .document
            .pages()
            .iter()
            .all(|page| page.sheet_side().is_none())
    );
    assert_eq!(workspace.edits.marked, [1, 3].into());
}

#[test]
fn the_arrows_stay_in_the_side_choices_without_hijacking_the_number_field() {
    let mut view = selection_harness("");
    view.run();
    view.key_press(Key::ArrowRight);
    view.run();
    assert_eq!(view.state().0.edits.page_side, None);
    view.key_press(Key::Tab);
    view.run();
    for (key, side) in [
        (Key::ArrowRight, Some(SheetSide::Front)),
        (Key::ArrowDown, Some(SheetSide::Back)),
        (Key::ArrowRight, None),
        (Key::ArrowLeft, Some(SheetSide::Back)),
        (Key::ArrowUp, Some(SheetSide::Front)),
    ] {
        view.key_press(key);
        view.run();
        assert_eq!(view.state().0.edits.page_side, side, "{key:?}");
    }
    view.key_press_modifiers(Modifiers::ALT, Key::A);
    view.run();
    view.key_press(Key::Enter);
    view.run();
    assert!(!view.state().2);
    assert_eq!(view.state().0.edits.page_side, None);
    view.key_press_modifiers(Modifiers::ALT, Key::F);
    view.run();
    view.get_by_label("3 fronts");
    view.get_by_label("Pages 1, 3, 5");
    view.get_by_label("Pair and select").click();
    view.run();
    assert!(view.state().2);
    assert_eq!(view.state().0.edits.marked, [0, 2, 4].into());
}

#[test]
fn recorded_sides_and_their_page_numbers_fit_above_the_actions() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let context = egui::Context::default();
        context.set_theme(appearance);
        theme::configure(&context);
        let mut workspace = document();
        let mut pages = workspace.document.pages().to_vec();
        PageSelection::all(&pages)
            .unwrap()
            .record_sides(&mut pages)
            .unwrap();
        pages.swap(0, 3);
        workspace.document = Default::default();
        workspace.document.append(pages);
        workspace.edits.page_side = Some(SheetSide::Back);
        for scale in [1., 1.25, 1.5, 2.] {
            let mut draw =
                |ui: &mut egui::Ui| assert!(!content(&mut workspace, ui, &mut String::new()));
            tool_labels(&context, scale, SELECTION_SIZE, &mut draw);
            let labels = tool_labels(&context, scale, SELECTION_SIZE, draw);
            let hint = "Only pages with a recorded side are included.";
            for label in ["2 backs", "Pages 1-2", hint, "Backs", "Select", "Cancel"] {
                assert!(
                    labels.contains_key(label),
                    "{label} is clipped at {scale}. Visible labels {labels:?}"
                );
            }
            assert!((labels["2 backs"].center().y - labels["Pages 1-2"].center().y).abs() <= 1.);
            assert!(labels["2 backs"].right() + theme::SECTION_SPACE < labels["Pages 1-2"].left());
            assert!(labels[hint].bottom() + theme::SECTION_SPACE <= labels["Select"].top());
        }
    }
}
