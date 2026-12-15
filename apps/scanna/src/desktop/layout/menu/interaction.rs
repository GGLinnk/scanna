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

fn page_harness() -> Harness<'static, Workspace> {
    let mut workspace = Workspace::empty();
    assert!(!GoToPage.enabled(&workspace));
    let pages = ["North", "South", "East", "West", "Center"].map(|name| {
        scanna::Page::from_image(image::DynamicImage::new_rgb8(48, 36), name.into()).unwrap()
    });
    workspace.document.append(pages.into());
    workspace.document.assign_group(&[0, 2], "Receipts");
    let mut view = menu_harness(MIN_WINDOW_SIZE, 1.5, workspace);
    let ctx = view.ctx.clone();
    view.state_mut().select_group("Receipts", &ctx);
    view.run();
    view
}

#[test]
fn dismissing_the_page_explanation_preserves_the_invalid_draft_and_selection() {
    let mut view = page_harness();
    view.key_press(Key::F6);
    view.run();
    view.event(egui::Event::Text("6".into()));
    view.key_press(Key::Enter);
    view.run();
    let issue = "Enter a page number from 1 to 5.";
    let original = view.get_by_label("2 selected").rect();
    view.key_press(Key::Tab);
    view.run_steps(4);
    view.key_press(Key::Escape);
    view.run_steps(4);
    assert!(view.get_by_label(issue).is_focused());
    assert_eq!(
        view.get_by_label("Page number").value().as_deref(),
        Some("6")
    );
    assert_eq!(view.get_by_label("2 selected").rect(), original);
    assert_eq!(view.state().indices(), [0, 2]);
    view.key_press(Key::Tab);
    view.run_steps(4);
    assert!(view.query_by_label(issue).is_none());
    assert_eq!(
        view.get_by_label("Page number").value().as_deref(),
        Some("1")
    );
}

#[test]
fn tab_visits_the_error_before_leaving_the_page_number() {
    let mut view = page_harness();
    view.key_press(Key::F6);
    view.run();
    view.event(egui::Event::Text("6".into()));
    view.key_press(Key::Enter);
    view.run();
    let issue = "Enter a page number from 1 to 5.";
    let original = view.get_by_label("2 selected").rect();
    view.key_press(Key::Tab);
    view.run_steps(4);
    assert!(view.query_all_by_label(issue).any(|node| node.is_focused()));
    assert_eq!(
        view.get_by_label("Page number").value().as_deref(),
        Some("6")
    );
    assert_eq!(view.get_by_label("2 selected").rect(), original);
    view.key_press(Key::Tab);
    view.run_steps(4);
    assert!(view.get_by_label("2 selected").is_focused());
    assert_eq!(
        view.get_by_label("Page number").value().as_deref(),
        Some("1")
    );
    assert!(view.query_by_label(issue).is_none());
    assert_eq!(view.state().indices(), [0, 2]);
}

#[test]
fn the_number_field_commits_only_valid_source_pages() {
    let mut view = page_harness();
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    let message = view.state().status.text.clone();
    view.key_press(Key::F6);
    view.run();
    let field = "Page number";
    assert!(view.get_by_label(field).is_focused());
    assert_eq!(view.get_by_label(field).value().as_deref(), Some("1"));
    for draft in ["6", "0", "2-4", "99999999999999999999999999999999999999"] {
        view.event(egui::Event::Text(draft.into()));
        view.run();
        assert_eq!(view.get_by_label(field).value().as_deref(), Some(draft));
        view.key_press(Key::Enter);
        view.run();
        view.get_by_label("Enter a page number from 1 to 5.");
        assert!(view.get_by_label(field).is_focused());
        assert_eq!(view.state().indices(), [0, 2]);
        assert_eq!(view.state().document.selection(), Some(0));
    }
    view.key_press_modifiers(command, Key::End);
    view.run();
    assert_eq!(view.state().document.selection(), Some(0));
    view.key_press(Key::Escape);
    view.run();
    assert!(!view.get_by_label(field).is_focused());
    assert_eq!(view.get_by_label(field).value().as_deref(), Some("1"));
    assert_eq!(view.state().indices(), [0, 2]);
    assert_eq!(view.state().status.text, message);
    assert!(
        view.query_by_label("Enter a page number from 1 to 5.")
            .is_none()
    );

    view.get_by_label(field).click();
    view.run();
    view.event(egui::Event::Text("4".into()));
    view.run();
    assert_eq!(view.state().indices(), [0, 2]);
    assert_eq!(view.state().document.selection(), Some(0));
    view.key_press(Key::Enter);
    view.run();
    assert_eq!(view.state().indices(), [3]);
    assert_eq!(view.state().document.selection(), Some(3));
    assert!(!view.get_by_label(field).is_focused());
    assert!(view.state().edits.history.is_empty());
}

#[test]
fn view_menu_and_keyboard_navigate_sources_independently_of_export_areas() {
    let mut view = page_harness();
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    let ctx = view.ctx.clone();
    view.state_mut().select(1, &ctx);
    view.state_mut().frame_book();
    view.run();
    view.get_by_label("of 5");
    view.get_by_label("6 pages on export");
    view.key_press_modifiers(Modifiers::ALT, Key::V);
    view.run();
    view.key_press(Key::G);
    view.run();
    assert!(view.get_by_label("Page number").is_focused());
    view.event(egui::Event::Text("6".into()));
    view.run();
    view.key_press(Key::Enter);
    view.run();
    assert_eq!(view.state().document.selection(), Some(1));
    view.event(egui::Event::Text("3".into()));
    view.run();
    view.key_press(Key::Enter);
    view.run();
    assert_eq!(view.state().document.selection(), Some(2));
    for (key, target, label, action) in [
        (Key::End, 4, "Last page", LastPage),
        (Key::Home, 0, "First page", FirstPage),
    ] {
        view.key_press_modifiers(command, key);
        view.run();
        assert_eq!(view.state().document.selection(), Some(target));
        assert!(!action.enabled(view.state()));
        view.state_mut().select(1, &ctx);
        view.run();
        view.get_by_label("View").click();
        view.run();
        view.get_by_label_contains(label).click();
        view.run();
        assert_eq!(view.state().document.selection(), Some(target));
        assert_eq!(
            view.get_by_label("Page number").value(),
            Some((target + 1).to_string())
        );
    }
}

#[test]
fn the_finish_action_waits_for_the_transfer_and_keeps_cancellation_available() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let mut workspace = Workspace::empty();
        let device = scanna::Scanner::sample();
        workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
        workspace.scanner.select_device(device);
        workspace.scanner.reset_for_source(0);
        assert!(workspace.configure_flatbed_series(60, None));
        let mut view = menu_harness(MIN_WINDOW_SIZE, 1.5, workspace);
        view.ctx.set_theme(appearance);
        let ctx = view.ctx.clone();
        view.state_mut().start_series(&ctx);
        view.run_steps(4);
        let finish = view.get_by_label("Finish after scan").rect();
        let cancel = view.get_by_label("Cancel scan").rect();
        let next = view.get_by_label("Scan now").rect();
        assert!(cancel.bottom() <= next.top() && next.bottom() <= finish.top());
        assert!(Finish.enabled(view.state()));
        if appearance == egui::Theme::Light {
            view.get_by_label("Finish after scan").click();
        } else {
            view.key_press_modifiers(Modifiers::ALT, Key::S);
            view.run_steps(4);
            view.key_press(Key::F);
        }
        view.run_steps(4);
        view.get_by_label("Last scan");
        assert!(!Finish.enabled(view.state()));
        assert!(Cancel.enabled(view.state()));
        assert!(view.state().series().unwrap().finish_requested());
        let transfer = view.state().active_scan().unwrap().clone();
        assert!(!transfer.cancellation_requested());
        assert_eq!(view.get_by_label("Cancel scan").rect(), cancel);
        assert_eq!(view.get_by_label("Finish after scan").rect(), finish);
        assert_eq!(view.get_by_label("Scan now").rect(), next);
        if appearance == egui::Theme::Dark {
            view.get_by_label("Cancel scan").click();
            view.run_steps(4);
            assert!(transfer.cancellation_requested());
        }
        view.state_mut().finish_pending_for_test(&ctx);
        assert!(view.state().series().is_none());
        if appearance == egui::Theme::Light {
            assert_eq!(view.state().document().pages().len(), 1);
        }
    }
}

#[test]
fn the_duplex_checkbox_and_scan_menu_control_the_same_setting() {
    use scanna::DuplexBack::{AsScanned, Rotate180};
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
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
fn skipping_blank_backs_matches_the_menu_and_never_overrides_full_cleanup() {
    let mut w = Workspace::empty();
    let device = scanna::Scanner::sample();
    w.scanner.sources = scanna::scanner::sources(&device).unwrap();
    w.scanner.select_device(device);
    w.scanner.reset_for_source(0);
    assert!(!SkipBlankBacks.enabled(&w));
    assert!(w.configure_feeder_series("duplex-mixed", 0, None));
    let mut view = menu_harness(MIN_WINDOW_SIZE, 1.5, w);
    view.run();
    view.get_by_label("Skip blank backs").click();
    view.run();
    assert!(view.state().skips_blank_backs());
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    view.get_by_label_contains("Keep blank backs").click();
    view.run();
    assert!(!view.state().skips_blank_backs());
    view.get_by_label("Skip blank backs").click();
    view.run();
    assert!(view.state_mut().configure_feeder_series("adf", 0, None));
    view.run();
    assert!(!view.state().skips_blank_backs());
    assert!(view.query_by_label("Skip blank backs").is_none());
    assert!(view.state_mut().configure_feeder_series("duplex", 0, None));
    assert!(view.state_mut().set_skip_blank_backs(true));
    view.state_mut().scanner.options.cleanup.skip_blank = true;
    view.get_by_label("Adjust").click();
    view.run();
    assert!(!view.state().scanner.skip_blank_backs);
    view.get_by_label("Capture").click();
    view.run();
    view.get_by_label("All blanks skipped");
    assert!(!SkipBlankBacks.enabled(view.state()));
    assert!(!view.state_mut().set_skip_blank_backs(true));
}

#[test]
fn the_tools_menu_opens_by_click_and_by_alt_in_both_layouts() {
    for size in [MIN_WINDOW_SIZE, WINDOW_SIZE] {
        let mut harness = menu_harness(size, 1., Workspace::empty());
        harness.run();
        harness.get_by_label("Tools").click();
        harness.run();
        assert!(!harness.state().menu.keyboard);
        for heading in ["Image", "Areas", "Analysis", "Sources"] {
            harness.get_by_label(heading);
        }
        harness.get_by_label_contains("Use image as scanner");
        harness.get_by_label("Use sample scanner");
        harness.get_by_label_contains("Adjustments").click();
        harness.run();
        assert!(harness.state().edits.adjusting);
        harness.get_by_label("Color treatment");
        harness.key_press_modifiers(Modifiers::ALT, Key::T);
        harness.run();
        assert!(harness.state().menu.keyboard);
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

#[test]
fn the_half_turn_works_from_a_menu_a_mnemonic_and_an_accelerator() {
    use scanna::Page;

    for size in [MIN_WINDOW_SIZE, WINDOW_SIZE] {
        let mut workspace = Workspace::empty();
        assert!(!HalfTurn.enabled(&workspace));
        let pages = ["North", "South", "East", "West"].map(|name| {
            Page::from_image(image::DynamicImage::new_luma8(48, 36), name.into()).unwrap()
        });
        workspace.document.append(pages.into());
        workspace
            .document
            .record_sides(&"1-4".parse().unwrap())
            .unwrap();
        workspace.document.assign_group(&[0, 2], "Receipts");
        let mut view = menu_harness(size, 1.5, workspace);
        let ctx = view.ctx.clone();
        view.state_mut().select_group("Receipts", &ctx);
        view.run();
        view.get_by_label_contains("2   South\nBack");
        let original = view.state().document.clone();
        let command = Modifiers::COMMAND | Modifiers::CTRL;
        for route in 0..3 {
            if route == 0 {
                view.get_by_label("Page").click();
                view.run();
                view.get_by_label_contains("Rotate 180°").click();
            } else if route == 1 {
                view.key_press_modifiers(Modifiers::ALT, Key::P);
                view.run();
                view.key_press(Key::O);
            } else {
                view.key_press_modifiers(command, Key::Num2);
            }
            view.run();
            assert_eq!(view.state().status.text, "Rotated 2 pages by 180°.");
            assert_eq!(view.state().edits.history.len(), 1);
            assert_eq!(view.state().indices(), [0, 2]);
            assert_eq!(view.state().document.selection(), Some(0));
            for (i, page) in view.state().document.pages().iter().enumerate() {
                let mut expected = original.pages()[i].clone();
                if i == 0 || i == 2 {
                    expected.rotate_half_turn();
                }
                assert!(expected.same_view(page));
            }
            view.key_press_modifiers(command, Key::Z);
            view.run();
            assert!(
                view.state()
                    .document
                    .pages()
                    .iter()
                    .zip(original.pages())
                    .all(|(p, q)| p.same_view(q))
            );
            assert_eq!(view.state().indices(), [0, 2]);
        }
        view.get_by_label_contains("2   South").click();
        view.run();
        assert_eq!(view.state().indices(), [1]);
        view.key_press_modifiers(command, Key::Num2);
        view.run();
        assert_eq!(view.state().status.text, "Rotated 1 page by 180°.");
        assert_eq!(view.state().document.selection(), Some(1));
    }
}

#[test]
fn the_preview_and_page_menu_share_one_orientation_edit_per_selection() {
    use scanna::PageOrientation::{Landscape, Portrait};

    let mut workspace = Workspace::empty();
    let pages = [(48, 36), (36, 48), (30, 30), (48, 36)].map(|(width, height)| {
        scanna::Page::from_image(image::DynamicImage::new_luma8(width, height), "Form".into())
            .unwrap()
    });
    workspace.document.append(pages.into());
    workspace.document.assign_group(&[0, 1, 2], "Forms");
    let mut view = menu_harness(MIN_WINDOW_SIZE, 1.5, workspace);
    let ctx = view.ctx.clone();
    assert!(view.state_mut().select_group("Forms", &ctx));
    view.run();
    let original = view.state().document.clone();
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    for (target, key, number) in [
        (Portrait, Key::U, Key::Num1),
        (Landscape, Key::D, Key::Num2),
    ] {
        for route in 0..3 {
            view.get_by_label("Mixed");
            assert!(Orient(target).enabled(view.state()));
            match route {
                0 => view.get_by_label(target.label()).click(),
                1 => {
                    view.key_press_modifiers(Modifiers::ALT, Key::P);
                    view.run();
                    view.key_press(key);
                }
                _ => view.key_press_modifiers(command | Modifiers::SHIFT, number),
            }
            view.run();
            let status = format!("Turned 1 page to {}.", target.label().to_lowercase());
            assert_eq!(view.state().status.text, status, "route {route}");
            assert!(!Orient(target).enabled(view.state()));
            view.get_by_label(target.label()).click();
            view.run();
            let state = view.state();
            assert_eq!(state.edits.history.len(), 1);
            assert_eq!(state.indices(), [0, 1, 2]);
            assert_eq!(state.document.selection(), Some(0));
            let pages = state.document.pages();
            assert_eq!(pages[0].orientation(), Some(target));
            assert_eq!(pages[1].orientation(), Some(target));
            for index in [2, 3] {
                assert!(pages[index].same_view(&original.pages()[index]));
            }
            view.key_press_modifiers(command, Key::Z);
            view.run();
            assert!(
                view.state()
                    .document
                    .pages()
                    .iter()
                    .zip(original.pages())
                    .all(|(p, q)| p.same_view(q))
            );
        }
    }
    view.get_by_label("Portrait").focus();
    view.run();
    view.key_press(Key::ArrowRight);
    view.run();
    assert!(view.get_by_label("Landscape").is_focused());
    assert_eq!(
        view.state().document.pages()[1].orientation(),
        Some(Landscape)
    );
    view.key_press(Key::ArrowLeft);
    view.run();
    assert!(view.get_by_label("Portrait").is_focused());
    assert_eq!(
        view.state().document.pages()[0].orientation(),
        Some(Portrait)
    );
    view.key_press_modifiers(command, Key::Z);
    view.run();
    assert_eq!(
        view.state().document.pages()[0].orientation(),
        Some(Landscape)
    );
    view.state_mut().select(2, &ctx);
    view.run();
    view.get_by_label("Square");
    assert!(!Orient(Portrait).enabled(view.state()));
    assert!(!Orient(Landscape).enabled(view.state()));
    view.get_by_label("Scanner bed").focus();
    view.run();
    view.key_press_modifiers(command, Key::B);
    view.run();
    assert!(view.query_by_label("Square").is_none());
    assert!(view.get_by_label("Scanner bed").is_focused());
    view.key_press_modifiers(command, Key::L);
    view.run();
    view.get_by_label("Square");
    assert!(view.get_by_label("Scanner bed").is_focused());
}
