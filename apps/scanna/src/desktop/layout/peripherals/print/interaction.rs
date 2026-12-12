use super::*;
use egui::{Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};
use scanna::Page;

#[test]
fn preview_navigation_keeps_the_range_and_recovers_from_an_invalid_page() {
    let mut workspace = Workspace::empty();
    let pages = ["North", "South", "West"]
        .map(|name| Page::from_image(image::DynamicImage::new_luma8(48, 36), name.into()).unwrap());
    workspace.document.append(pages.into());
    workspace.printer.visible = true;
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(|ui, workspace| content(workspace, ui, true), workspace);
    harness.run_steps(3);
    harness.get_by_label("Range").click();
    harness.run_steps(3);
    harness.get_by_label("Page numbers").type_text("1, 4");
    harness.run_steps(3);
    assert_eq!(harness.state().print_page_count(), Some(0));
    harness.get_by_label_contains("Choose page numbers");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.get_by_label("Page numbers").type_text("1, 3");
    harness.run_steps(3);
    assert_eq!(harness.state().print_page_count(), Some(2));
    harness.get_by_label_contains("Next output page").click();
    harness.run_steps(3);
    assert_eq!(
        harness.state().print_preview_page().unwrap().source.index(),
        2
    );
    harness.get_by_label("Enlarge preview").click();
    harness.run_steps(3);
    harness.get_by_label("Back to settings");
    assert!(harness.query_by_label("Print").is_none());
    harness
        .get_by_label_contains("Previous output page")
        .click();
    harness.run_steps(3);
    assert_eq!(
        harness.state().print_preview_page().unwrap().source.index(),
        0
    );
    harness.key_press_modifiers(Modifiers::ALT, Key::V);
    harness.run_steps(3);
    harness.get_by_label("Enlarge preview");
    assert_eq!(harness.state().printer.range, "1, 3");
    assert!(harness.state().worker.is_none());
}
