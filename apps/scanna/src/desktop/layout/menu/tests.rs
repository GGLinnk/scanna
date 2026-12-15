use super::*;

fn send(w: &mut Workspace, ctx: &egui::Context, modifiers: Modifiers, key: Option<Key>) {
    let mut events: Vec<_> = key
        .into_iter()
        .map(|key| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        })
        .collect();
    events.insert(0, egui::Event::ModifiersChanged(modifiers));
    ctx.run_ui(
        egui::RawInput {
            events,
            focused: true,
            ..Default::default()
        },
        |ui| {
            handle_menu(w, ui.ctx());
            draw(w, ui);
        },
    )
    .drop_without_applying_deltas();
    if let Some(key) = key {
        let released = egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers,
        };
        ctx.run_ui(
            egui::RawInput {
                events: vec![released, egui::Event::ModifiersChanged(Modifiers::NONE)],
                focused: true,
                ..Default::default()
            },
            |ui| {
                handle_menu(w, ui.ctx());
            },
        )
        .drop_without_applying_deltas();
    }
}

#[test]
fn the_read_shortcut_reopens_edits_after_the_last_source_is_removed() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    assert!(!Read.enabled(&w));
    w.receive_test_scan(&ctx);
    w.scanner.options.export.recognition.provider = scanna::OcrProvider::Block;
    Read.run(&mut w, &ctx);
    w.finish_pending_for_test(&ctx);
    let reading = w.edits.reading.as_mut().unwrap();
    reading.text[0] = "Corrected number".into();
    reading.draft_changed();
    reading.visible = false;
    w.remove(&ctx);
    assert!(w.document.page().is_none());
    assert!(w.recognized_page().is_none());
    send(
        &mut w,
        &ctx,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Some(Key::T),
    );
    assert_eq!(
        w.recognized_page().map(|(_, text)| text),
        Some("Corrected number")
    );
    w.read_selection(&ctx);
    assert!(w.worker.is_none());
    assert!(
        w.edits.reading.as_ref().unwrap().state == crate::desktop::workspace::ReadingState::Ready
    );
    w.edits.reading.as_mut().unwrap().visible = false;
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::P));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::T));
    assert_eq!(
        w.recognized_page().map(|(_, text)| text),
        Some("Corrected number")
    );
    assert!(w.worker.is_none());
}

#[test]
fn moving_a_selection_retains_groups_focus_and_the_undo_boundary() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    for _ in 0..5 {
        w.receive_test_scan(&ctx);
    }
    w.document.assign_group(&[0, 2, 3], "Invoices");
    w.select_group("Invoices", &ctx);
    let initial = w.document.clone();
    let history = w.edits.history.len();
    let verify = |w: &Workspace, expected: &[usize], focused: usize| {
        assert_eq!(w.document.selection(), Some(focused));
        assert_eq!(w.edits.marked, expected.iter().copied().collect());
        let invoices = initial.collect_pages(Some("Invoices"));
        assert_eq!(w.output_pages().len(), invoices.len());
        for (page, original) in w.output_selection().zip(invoices) {
            assert!(page.same_view(&original));
        }
    };
    verify(&w, &[0, 2, 3], 0);
    assert!(Earlier.enabled(&w));
    assert!(!Previous.enabled(&w));
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::ArrowLeft));
    verify(&w, &[0, 1, 2], 0);
    assert_eq!(w.status.text, "Selection moved to pages 1-3.");
    assert!(!Earlier.enabled(&w));
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::ArrowLeft));
    assert_eq!(w.edits.history.len(), history + 1);
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::Z));
    verify(&w, &[0, 2, 3], 0);
    w.redo(&ctx);
    verify(&w, &[0, 1, 2], 0);
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::P));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::M));
    verify(&w, &[1, 2, 3], 1);
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::ArrowRight));
    verify(&w, &[2, 3, 4], 2);
    assert!(!Later.enabled(&w));
    assert!(Next.enabled(&w));
    assert_eq!(w.edits.history.len(), history + 3);
}

#[test]
fn the_scan_area_accelerator_and_mnemonic_open_the_editor_outside_a_series() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    assert!(!ScanArea.enabled(&workspace));
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    send(&mut workspace, &ctx, Modifiers::ALT, Some(Key::S));
    send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::E));
    assert!(workspace.area_draft.take().is_some());
    send(
        &mut workspace,
        &ctx,
        Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT,
        Some(Key::C),
    );
    assert!(workspace.area_draft.is_some());
    assert!(workspace.scanner.begin_series());
    assert!(!ScanArea.enabled(&workspace));
}

#[test]
fn access_keys_and_accelerators_are_unique_within_their_scope() {
    let mut keys = std::collections::HashSet::new();
    let mut shortcuts = Vec::new();
    for (heading, key, entries) in MENUS {
        assert!(keys.insert(key) && heading.to_uppercase().contains(key.name()));
        assert!(
            entries.len() <= 12,
            "{heading} has {} entries",
            entries.len()
        );
        let mut letters = std::collections::HashSet::new();
        for &(name, letter, command) in entries {
            assert!(
                letters.insert(letter) && name.to_uppercase().contains(letter.name()),
                "{name}"
            );
            if let Some(shortcut) = command.shortcut() {
                assert!(!shortcuts.contains(&shortcut), "{name}");
                shortcuts.push(shortcut);
            }
        }
    }
}

#[test]
fn alt_release_arrows_escape_and_item_mnemonics_follow_the_menu() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    send(&mut w, &ctx, Modifiers::ALT, None);
    send(&mut w, &ctx, Modifiers::NONE, None);
    assert_eq!(w.menu.focus, Some(0));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::ArrowDown));
    assert!(w.menu.open);
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::ArrowLeft));
    assert_eq!(w.menu.focus, Some(MENUS.len() - 1));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::Escape));
    assert!(!w.menu.active());
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::F));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::R));
    assert!(w.preferences.visible && !w.menu.active());
}

#[test]
fn a_tool_window_does_not_disable_main_window_shortcuts() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    let page =
        scanna::Page::from_image(image::DynamicImage::new_rgb8(24, 12), "Demo".into()).unwrap();
    w.document.append(vec![page]);
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    send(&mut w, &ctx, ctrl, Some(Key::Comma));
    assert!(w.preferences.visible);
    send(&mut w, &ctx, ctrl, Some(Key::R));
    assert_eq!(w.document.page().unwrap().dimensions(), [12, 24]);
    send(&mut w, &ctx, ctrl, Some(Key::Z));
    assert_eq!(w.document.page().unwrap().dimensions(), [24, 12]);
    assert!(w.preferences.visible);
}

#[test]
fn keyboard_navigation_skips_unavailable_commands() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::F));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::ArrowDown));
    assert!(MENUS[0].2[w.menu.row].2 == Profiles);
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::ArrowUp));
    assert!(MENUS[0].2[w.menu.row].2 == Open);
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::ArrowUp));
    assert!(MENUS[0].2[w.menu.row].2 == Quit);
}

#[test]
fn export_shortcuts_keep_their_destination_when_the_menu_has_focus() {
    let folder = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    for modifier in [Modifiers::CTRL, Modifiers::MAC_CMD] {
        let shortcut = modifier | Modifiers::COMMAND;
        for key in [Key::F10, Key::F] {
            let mut workspace = Workspace::empty();
            workspace.receive_test_scan(&ctx);
            workspace.last_folder = Some(folder.path().to_owned());
            workspace.scanner.options.output.directory = folder.path().to_owned();
            assert!(SaveToProfile.enabled(&workspace));
            if key == Key::F10 {
                send(&mut workspace, &ctx, Modifiers::NONE, Some(key));
                assert!(workspace.menu.active() && !workspace.menu.open);
            } else {
                send(&mut workspace, &ctx, Modifiers::ALT, Some(key));
                assert!(workspace.menu.open);
            }
            send(&mut workspace, &ctx, shortcut, Some(Key::S));
            assert!(!workspace.menu.active());
            assert!(workspace.worker.is_none());
            assert_eq!(workspace.files.len(), 1);
            assert!(folder.path().read_dir().unwrap().next().is_none());
        }
    }
}

#[test]
fn unavailable_and_unassigned_chords_leave_the_current_menu_intact() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    send(&mut workspace, &ctx, Modifiers::ALT, Some(Key::F));
    let before = (workspace.menu.focus, workspace.menu.row);
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    // R alone opens preferences. Ctrl+R cannot rotate an empty document.
    for modifiers in [command, command | Modifiers::ALT] {
        send(&mut workspace, &ctx, modifiers, Some(Key::R));
        assert!(workspace.menu.open && !workspace.preferences.visible);
        assert_eq!((workspace.menu.focus, workspace.menu.row), before);
    }
    send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::R));
    assert!(workspace.preferences.visible && !workspace.menu.active());
}

#[test]
fn save_to_profile_uses_the_marked_pages_and_never_opens_a_picker() {
    use crate::desktop::worker::Outcome;
    use std::time::{Duration, Instant};

    let folder = tempfile::tempdir().unwrap();
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    let mut pages = Vec::new();
    for width in [24, 28, 32] {
        let image = image::DynamicImage::new_rgb8(width, 12);
        pages.push(scanna::Page::from_image(image, "Demo".into()).unwrap());
    }
    workspace.document.append(pages);
    workspace.edits.marked = [0, 2].into();
    workspace.export_format = scanna::ExportFormat::Tiff;
    let shortcut = Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT;
    send(&mut workspace, &context, shortcut, Some(Key::F));
    assert!(workspace.worker.is_none() && workspace.files.is_empty());
    workspace.scanner.options.output.directory = folder.path().to_owned();
    workspace.scanner.options.output.template = "../invalid".into();
    assert!(!SaveToProfile.enabled(&workspace));
    workspace.scanner.options.output.template = "{profile}/Scan {counter:02}".into();
    assert!(SaveToProfile.enabled(&workspace));
    for name in ["Scan 01.tiff", "Scan 02.tiff"] {
        if name == "Scan 01.tiff" {
            send(&mut workspace, &context, Modifiers::ALT, Some(Key::F));
            send(&mut workspace, &context, Modifiers::NONE, Some(Key::S));
        } else {
            send(&mut workspace, &context, shortcut, Some(Key::F));
        }
        let mut worker = workspace
            .worker
            .take()
            .expect("Both shortcuts start an export");
        let deadline = Instant::now() + Duration::from_secs(8);
        let paths = loop {
            if let Some(outcome) = worker.poll() {
                let Outcome::BatchExport(paths) = outcome else {
                    panic!("Expected a folder export")
                };
                let (paths, saved) = paths.unwrap();
                assert_eq!(saved.unwrap().len(), 2);
                break paths;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(paths, [folder.path().join("Default").join(name)]);
        let imported = scanna::ImportBatch::from_paths(paths);
        let sizes: Vec<_> = imported
            .pages
            .iter()
            .map(scanna::Page::dimensions)
            .collect();
        assert_eq!(sizes, [[24, 12], [32, 12]]);
        assert!(workspace.files.is_empty());
    }
    assert!(folder.path().join("Default/Scan 01.tiff").is_file());
    assert!(!workspace.scanner.options.output.automatic);
}

#[test]
fn reviewing_blank_backs_uses_whole_or_marked_pairs_without_mutating_the_document() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    assert!(!SelectBlankBacks.enabled(&w));
    w.receive_mixed_stack(&ctx);
    let history = w.edits.history.len();
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::T));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::K));
    assert_eq!(w.edits.marked, [1, 5].into());
    assert_eq!(w.document.selection(), Some(1));
    assert_eq!(w.edits.history.len(), history);
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::Delete));
    assert_eq!(w.document.pages().len(), 6);
    send(&mut w, &ctx, command, Some(Key::Z));
    assert_eq!(w.edits.marked, [1, 5].into());
    assert_eq!(w.document.pages().len(), 8);
    w.document.assign_group(&[1, 2, 4, 7], "Receipts");
    assert!(w.select_group("Receipts", &ctx));
    send(&mut w, &ctx, command, Some(Key::K));
    assert_eq!(w.edits.marked, [2].into());
    assert_eq!(w.document.selection(), Some(2));
    assert!(!SelectBlankBacks.enabled(&w));
    w.select_indices([1, 3, 5].into(), &ctx);
    send(&mut w, &ctx, command, Some(Key::K));
    assert_eq!(w.edits.marked, [1, 3, 5].into());
    assert!(w.status.text.contains("No blank backs"));
    w.edits.marked.insert(8);
    assert!(!SelectBlankBacks.enabled(&w));
}

#[test]
fn a_single_recorded_back_can_be_reviewed_and_turned_without_a_matching_front() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.receive_mixed_stack(&ctx);
    let mut pages = w.document.pages().to_vec();
    scanna::PageSelection::all(&pages)
        .unwrap()
        .record_sides(&mut pages)
        .unwrap();
    w.document = Default::default();
    w.document.append(pages);
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    w.select_indices([0, 2, 4].into(), &ctx);
    assert!(!SelectBlankBacks.enabled(&w));
    assert!(!SelectedBacks.enabled(&w));
    w.select_indices([1].into(), &ctx);
    assert!(SelectBlankBacks.enabled(&w));
    assert!(SelectedBacks.enabled(&w));
    send(&mut w, &ctx, command, Some(Key::K));
    assert_eq!(w.edits.marked, [1].into());
    let original = w.document.pages()[1].clone();
    send(&mut w, &ctx, command, Some(Key::U));
    assert!(!w.document.pages()[1].same_view(&original));
    send(&mut w, &ctx, command, Some(Key::Z));
    assert!(w.document.pages()[1].same_view(&original));
    w.select_indices([1, 8].into(), &ctx);
    assert!(!SelectedBacks.enabled(&w));
    assert!(!SelectBlankBacks.enabled(&w));
}

#[test]
fn turning_selected_backs_is_one_reversible_edit_in_document_order() {
    for shortcut in [false, true] {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::empty();
        assert!(!SelectedBacks.enabled(&workspace));
        for _ in 0..6 {
            workspace.receive_test_scan(&ctx);
        }
        let command = Modifiers::COMMAND | Modifiers::CTRL;
        workspace.edits.marked = [1].into();
        assert!(!SelectedBacks.enabled(&workspace));
        workspace.edits.marked.insert(6);
        assert!(!SelectedBacks.enabled(&workspace));
        workspace.document.assign_group(&[1, 3, 4], "Invoices");
        workspace.select_indices([1, 3, 4].into(), &ctx);
        workspace.document.select(3);
        workspace
            .document
            .page_mut()
            .unwrap()
            .set_areas(&scanna::Page::BOOK_SPREAD, scanna::AreaIndex(1))
            .unwrap();
        let origin = workspace.document.clone();
        let history = workspace.edits.history.len();
        assert!(SelectedBacks.enabled(&workspace));
        if shortcut {
            send(&mut workspace, &ctx, command, Some(Key::U));
        } else {
            send(&mut workspace, &ctx, Modifiers::ALT, Some(Key::P));
            send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::K));
        }
        assert_eq!(workspace.edits.history.len(), history + 1);
        assert_eq!(workspace.document.selection(), Some(3));
        assert_eq!(workspace.edits.marked, [1, 3, 4].into());
        let mut turned = origin.pages()[3].clone();
        turned.rotate(true);
        turned.rotate(true);
        for (index, page) in workspace.document.pages().iter().enumerate() {
            assert!(page.same_view(if index == 3 {
                &turned
            } else {
                &origin.pages()[index]
            }));
        }
        assert_eq!(workspace.page_areas().1, 1);
        assert_eq!(workspace.status.text, "Turned 1 back by 180°.");
        send(&mut workspace, &ctx, command, Some(Key::Z));
        assert!(
            workspace
                .document
                .pages()
                .iter()
                .zip(origin.pages())
                .all(|(page, original)| page.same_view(original))
        );
        assert_eq!(workspace.edits.marked, [1, 3, 4].into());
        send(
            &mut workspace,
            &ctx,
            command | Modifiers::SHIFT,
            Some(Key::Z),
        );
        assert!(workspace.document.pages()[3].same_view(&turned));
    }
}

#[test]
fn the_back_setting_locks_during_a_series_and_resets_on_a_source_change() {
    use scanna::DuplexBack::{AsScanned, Rotate180};
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    assert!(!workspace.set_duplex_back(Rotate180));
    assert!(!RotateBacks.enabled(&workspace));
    assert!(workspace.configure_feeder_series("duplex", 60, None));
    assert!(RotateBacks.enabled(&workspace));
    let shortcut = Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT;
    send(&mut workspace, &context, shortcut, Some(Key::U));
    assert_eq!(workspace.duplex_back(), Rotate180);
    send(&mut workspace, &context, Modifiers::ALT, Some(Key::S));
    send(&mut workspace, &context, Modifiers::NONE, Some(Key::B));
    assert_eq!(workspace.duplex_back(), AsScanned);
    assert!(workspace.set_duplex_back(Rotate180));
    assert!(workspace.scanner.begin_feeder());
    assert!(!workspace.set_duplex_back(AsScanned));
    assert!(!RotateBacks.enabled(&workspace));
    send(&mut workspace, &context, shortcut, Some(Key::U));
    assert_eq!(workspace.duplex_back(), Rotate180);
    workspace.end_series(&context);
    assert!(workspace.configure_feeder_series("adf", 0, None));
    assert_eq!(workspace.duplex_back(), AsScanned);
    assert!(!RotateBacks.enabled(&workspace));
}

#[test]
fn pending_group_edits_keep_scans_and_timer_shortcuts_inactive() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    assert!(workspace.configure_flatbed_series(60, None));
    assert!(workspace.scanner.begin_series());
    workspace.receive_test_scan(&ctx);
    workspace.scanner.begin_group_edit();
    assert!(NextGroup.enabled(&workspace) && Finish.enabled(&workspace));
    assert!(!Timer.enabled(&workspace) && !Scan.enabled(&workspace));
    send(
        &mut workspace,
        &ctx,
        Modifiers::CTRL | Modifiers::COMMAND,
        Some(Key::N),
    );
    assert!(!workspace.busy());
    assert!(workspace.scanner.timer_paused());
    workspace.scanner.group_draft = None;
    assert!(Scan.enabled(&workspace) && Timer.enabled(&workspace));
    assert!(workspace.scanner.timer_paused());
}

#[test]
fn the_timer_accepts_both_the_accelerator_and_the_scan_menu() {
    let context = egui::Context::default();
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    assert!(!Timer.enabled(&workspace));
    assert!(workspace.configure_flatbed_series(60, None));
    assert!(workspace.scanner.begin_series());
    workspace.receive_test_scan(&context);
    assert!(Timer.enabled(&workspace));
    let shortcut = Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT;
    send(&mut workspace, &context, shortcut, Some(Key::L));
    assert!(workspace.scanner.timer_paused());
    send(&mut workspace, &context, Modifiers::ALT, Some(Key::S));
    send(&mut workspace, &context, Modifiers::NONE, Some(Key::T));
    assert!(!workspace.scanner.timer_paused());
    assert!(!workspace.menu.active());
    assert_eq!(workspace.series().unwrap().captures(), 1);
    workspace.end_series(&context);
    assert!(!Timer.enabled(&workspace));
}

#[test]
fn tone_curve_and_apply_use_the_same_selection_from_the_menu_and_the_keyboard() {
    use crate::desktop::worker::Outcome;
    use std::time::{Duration, Instant};

    let shortcut = Modifiers::COMMAND | Modifiers::CTRL | Modifiers::SHIFT;
    for menu in [true, false] {
        let ctx = egui::Context::default();
        let mut w = Workspace::empty();
        assert!(!Apply.enabled(&w));
        let source = image::DynamicImage::new_luma16(9, 3);
        let page = scanna::Page::from_image(source, "Scan".into()).unwrap();
        w.document.append(vec![page.clone(), page.clone(), page]);
        assert!(!Apply.enabled(&w));
        let invoke = |w: &mut Workspace, key: Key, letter: Key| {
            if menu {
                send(w, &ctx, Modifiers::ALT, Some(Key::P));
                send(w, &ctx, Modifiers::NONE, Some(letter));
            } else {
                send(w, &ctx, shortcut, Some(key));
            }
        };
        invoke(&mut w, Key::E, Key::C);
        assert!(w.edits.adjusting && w.edits.focus_curve && !w.menu.active());
        w.edits.marked = [0, 2].into();
        w.scanner.options.cleanup.brightness = 1;
        assert!(Apply.enabled(&w));
        invoke(&mut w, Key::Enter, Key::Y);
        assert!(!Apply.enabled(&w));
        let mut worker = w.worker.take().unwrap();
        let end = Instant::now() + Duration::from_secs(8);
        let result = loop {
            if let Some(result) = worker.poll() {
                break result;
            }
            assert!(Instant::now() < end, "Adjustment timed out");
            std::thread::sleep(Duration::from_millis(5));
        };
        let Outcome::Adjusted(changes) = result else {
            panic!("Expected adjusted pages")
        };
        let changes = changes.unwrap();
        assert_eq!(changes.len(), 2);
        for ((index, page), expected) in changes.into_iter().zip([0, 2]) {
            assert_eq!(index, expected);
            let page = page.unwrap();
            assert_eq!(page.bits_per_channel(), 16);
            assert_eq!(page.render().unwrap().as_luma16().unwrap()[(0, 0)][0], 257);
        }
    }
}

#[test]
fn the_move_window_accepts_the_shortcut_and_page_menu_mnemonic() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    workspace.receive_test_scan(&ctx);
    assert!(!Place.enabled(&workspace));
    workspace.receive_test_scan(&ctx);
    assert!(Place.enabled(&workspace));
    send(
        &mut workspace,
        &ctx,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Some(Key::M),
    );
    assert!(workspace.move_draft.take().is_some());
    send(&mut workspace, &ctx, Modifiers::ALT, Some(Key::P));
    send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::P));
    assert!(workspace.move_draft.take().is_some());
    workspace.edits.marked = [0, 1].into();
    assert!(!Place.enabled(&workspace));
}

#[test]
fn the_current_area_and_one_sided_feeder_are_available_for_rescans() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    workspace.receive_test_scan(&ctx);
    workspace
        .scanner
        .use_regions(vec![[0., 0., 0.25, 1.], [0.25, 0., 1., 1.]], 1);
    let command = Modifiers::COMMAND | Modifiers::CTRL;
    assert!(Rescan.enabled(&workspace));
    send(
        &mut workspace,
        &ctx,
        command | Modifiers::SHIFT,
        Some(Key::K),
    );
    assert!(workspace.busy());
    workspace.finish_pending_for_test(&ctx);
    assert_eq!(workspace.document.pages().len(), 1);
    assert_eq!(workspace.document.page().unwrap().dimensions(), [990, 820]);
    assert_eq!(workspace.scanner.options.regions.len(), 2);
    assert_eq!(workspace.scanner.region, 1);
    for index in 0..workspace.scanner.sources.len() {
        workspace.scanner.reset_for_source(index);
        assert!(Insert.enabled(&workspace));
        assert_eq!(
            Rescan.enabled(&workspace),
            !workspace.scanner.sources[index].duplex
        );
    }
}

#[test]
fn shift_selection_via_arrows_and_the_edit_menu_respects_one_anchor() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    for _ in 0..5 {
        w.receive_test_scan(&ctx);
    }
    w.select(2, &ctx);
    let history = w.edits.history.len();
    send(&mut w, &ctx, Modifiers::SHIFT, Some(Key::ArrowRight));
    assert_eq!(w.indices(), [2, 3]);
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::E));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::F));
    assert_eq!(w.indices(), [2, 3, 4]);
    send(&mut w, &ctx, Modifiers::SHIFT, Some(Key::ArrowRight));
    assert_eq!(w.document.selection(), Some(4));
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::E));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::B));
    assert_eq!(w.indices(), [2, 3]);
    send(&mut w, &ctx, Modifiers::SHIFT, Some(Key::ArrowLeft));
    assert_eq!(w.output_pages().len(), 1);
    send(&mut w, &ctx, Modifiers::SHIFT, Some(Key::ArrowLeft));
    assert_eq!(w.indices(), [1, 2]);
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::D));
    send(&mut w, &ctx, Modifiers::SHIFT, Some(Key::ArrowLeft));
    assert_eq!(w.indices(), [0, 1]);
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::A));
    send(&mut w, &ctx, Modifiers::SHIFT, Some(Key::ArrowRight));
    assert_eq!(w.indices(), [0, 1]);
    assert_eq!(w.edits.history.len(), history);
}

#[test]
fn shift_selection_does_not_consume_text_field_events() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    w.receive_test_scan(&ctx);
    w.receive_test_scan(&ctx);
    w.select(0, &ctx);
    let mut name = "Receipts".to_owned();
    ctx.run_ui(Default::default(), |ui| {
        ui.text_edit_singleline(&mut name).request_focus();
    })
    .drop_without_applying_deltas();
    let event = egui::Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    };
    ctx.run_ui(
        egui::RawInput {
            focused: true,
            events: vec![event],
            ..Default::default()
        },
        |ui| {
            assert!(!handle_menu(&mut w, ui.ctx()));
            assert!(ui.input(|i| i.key_pressed(Key::ArrowRight)));
            ui.text_edit_singleline(&mut name);
        },
    )
    .drop_without_applying_deltas();
    assert!(w.edits.marked.is_empty());
    assert_eq!(w.document.selection(), Some(0));
}

#[test]
fn the_group_finder_and_ungroup_actions_follow_live_membership() {
    let ctx = egui::Context::default();
    let mut w = Workspace::empty();
    for _ in 0..3 {
        w.receive_test_scan(&ctx);
    }
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::J));
    assert!(w.edits.group_finder.is_none());
    w.document.assign_group(&[0, 2], "Travel");
    w.select(1, &ctx);
    assert!(!Ungroup.enabled(&w));
    send(&mut w, &ctx, Modifiers::COMMAND, Some(Key::J));
    assert!(w.edits.group_finder.take().is_some());
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::E));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::S));
    assert!(w.edits.group_finder.is_some());
    assert!(w.select_group("Travel", &ctx));
    send(&mut w, &ctx, Modifiers::ALT, Some(Key::E));
    send(&mut w, &ctx, Modifiers::NONE, Some(Key::N));
    assert!(w.document.groups().is_empty());
    assert!(!SelectGroup.enabled(&w));
    w.undo(&ctx);
    assert_eq!(w.document.group_counts(), [("Travel", 2)]);
    assert_eq!(w.indices(), [0, 2]);
}

#[test]
fn book_areas_follow_rotation_and_split_from_the_menu_and_the_keyboard() {
    for menu in [Some(Key::T), Some(Key::P), None] {
        let ctx = egui::Context::default();
        let mut w = Workspace::empty();
        assert!(!Book.enabled(&w));
        assert!(!Split.enabled(&w));
        w.receive_test_scan(&ctx);
        w.receive_test_scan(&ctx);
        w.document.assign_group(&[1], "Travel");
        let original = w.document.clone();
        let command = Modifiers::COMMAND | Modifiers::CTRL;
        let action = |w: &mut Workspace, key: Key, access: Key| {
            if let Some(menu) = menu {
                send(w, &ctx, Modifiers::ALT, Some(menu));
                send(w, &ctx, Modifiers::NONE, Some(access));
            } else {
                send(w, &ctx, command | Modifiers::SHIFT, Some(key));
            }
        };
        assert!(Book.enabled(&w));
        action(&mut w, Key::B, Key::B);
        assert!(Split.enabled(&w));
        assert_eq!(w.page_areas().0, scanna::Page::BOOK_SPREAD);
        assert!(NextArea.enabled(&w));
        for expected in [1, 0, 1] {
            send(&mut w, &ctx, Modifiers::ALT, Some(menu.unwrap_or(Key::T)));
            send(&mut w, &ctx, Modifiers::NONE, Some(Key::N));
            assert_eq!(w.page_areas().1, expected);
        }
        send(&mut w, &ctx, command, Some(Key::R));
        let rotated = w.page_areas().0.to_vec();
        assert_eq!(rotated, [[0., 0., 1., 0.5], [0., 0.5, 1., 1.]]);
        action(&mut w, Key::X, Key::G);
        assert!(!Split.enabled(&w));
        assert_eq!(w.document.pages().len(), 3);
        assert!(w.document.pages()[0].same_view(&original.pages()[0]));
        for view in &w.document.pages()[1..] {
            assert_eq!(view.dimensions(), [60, 40]);
            assert_eq!(view.group(), Some("Travel"));
        }
        send(&mut w, &ctx, command, Some(Key::Z));
        assert_eq!(w.document.pages().len(), 2);
        assert_eq!(w.page_areas().0, rotated);
        assert_eq!(w.page_areas().1, 1);
        assert!(Split.enabled(&w));
        send(&mut w, &ctx, command | Modifiers::SHIFT, Some(Key::Z));
        assert_eq!(w.document.pages().len(), 3);
        assert!(!Split.enabled(&w));
        for _ in 0..3 {
            send(&mut w, &ctx, command, Some(Key::Z));
        }
        assert!(w.document.pages()[1].same_view(&original.pages()[1]));
        assert!(w.page_areas().0.is_empty());
    }
}

#[test]
fn virtual_sources_keep_the_scan_keys_and_open_under_tools() {
    for menu in [Key::T, Key::S] {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::empty();
        send(&mut workspace, &ctx, Modifiers::ALT, Some(menu));
        send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::I));
        assert!(workspace.has_file_window("Choose scanner image"));
        assert!(!workspace.menu.active());
        send(&mut workspace, &ctx, Modifiers::ALT, Some(menu));
        send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::U));
        let scanner = workspace.scanner.selected_device().unwrap();
        assert_eq!(scanner.id, scanna::Scanner::sample().id);
        assert!(!workspace.menu.active());
    }
}

#[test]
fn tools_keep_the_original_page_mnemonics_and_open_directly() {
    let ctx = egui::Context::default();
    let mut workspace = Workspace::empty();
    for menu in [Key::T, Key::P] {
        send(&mut workspace, &ctx, Modifiers::ALT, Some(menu));
        send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::C));
        assert!(workspace.edits.adjusting && workspace.edits.focus_curve);
        assert!(!workspace.menu.active());
        workspace.edits.adjusting = false;
        workspace.edits.focus_curve = false;
    }
    send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::F10));
    send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::ArrowUp));
    assert!(MENUS[0].2[workspace.menu.row].2 == Quit);
    send(&mut workspace, &ctx, Modifiers::NONE, Some(Key::Tab));
    assert!(!workspace.menu.active());
}

#[test]
fn keyboard_navigation_leaves_only_the_active_title_highlighted() {
    use egui::{Event, Pos2, Rect, Shape};

    let ctx = egui::Context::default();
    theme::configure(&ctx);
    let mut workspace = Workspace::empty();
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            Pos2::ZERO,
            crate::desktop::MIN_WINDOW_SIZE.into(),
        )),
        ..Default::default()
    };
    let mut draw_title = |ui: &mut egui::Ui| {
        handle_menu(&mut workspace, ui.ctx());
        egui::Panel::top("test-title-bar")
            .frame(egui::Frame::NONE)
            .exact_size(super::super::TITLE_HEIGHT)
            .show(ui, |ui| {
                ui.set_height(super::super::TITLE_HEIGHT);
                draw(&mut workspace, ui);
            });
    };
    let first = ctx.run_ui(input.clone(), &mut draw_title);
    let titles = MENUS.map(|(name, key, _)| {
        let center = first
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                Shape::Text(text) if text.galley.text() == name => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        (key, center)
    });
    let title = |key| titles.iter().find(|t| t.0 == key).unwrap().1;
    let page = title(Key::P);
    first.drop_without_applying_deltas();
    input.events.push(Event::PointerMoved(page));
    ctx.run_ui(input.clone(), &mut draw_title)
        .drop_without_applying_deltas();
    input.events = vec![Event::Key {
        key: Key::V,
        physical_key: Some(Key::V),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::ALT,
    }];
    ctx.run_ui(input.clone(), &mut draw_title)
        .drop_without_applying_deltas();
    input.events.clear();
    let frame = ctx.run_ui(input, &mut draw_title);
    let style = ctx.global_style();
    let bar = style.visuals.selection.bg_fill;
    let highlighted: Vec<_> = frame
        .shapes
        .iter()
        .filter_map(|item| match &item.shape {
            Shape::Rect(rect)
                if titles.iter().any(|(_, center)| rect.rect.contains(*center))
                    && (rect.fill == bar
                        || rect.fill == theme::palette(&ctx).surface
                        || rect.fill == style.visuals.widgets.hovered.weak_bg_fill) =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        highlighted.len(),
        1,
        "Expected one highlighted title {highlighted:?}"
    );
    assert!(!highlighted[0].contains(page));
    assert!(highlighted[0].contains(title(Key::V)));
    assert!(frame.shapes.iter().any(
        |item| matches!(&item.shape, Shape::Text(text) if text.galley.text() == "Navigation")
    ));
    frame.drop_without_applying_deltas();
}

#[test]
fn every_menu_keeps_groups_and_accelerators_apart_at_the_smallest_window() {
    check_menu_layout(crate::desktop::MIN_WINDOW_SIZE);
}

#[test]
fn every_menu_uses_the_extra_height_for_targets_and_group_spacing() {
    check_menu_layout(crate::desktop::WINDOW_SIZE);
}

fn check_menu_layout(size: [f32; 2]) {
    use egui::{Pos2, Rect, Shape};

    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = Workspace::empty();
            workspace.receive_test_scan(&ctx);
            let screen = Rect::from_min_size(Pos2::ZERO, size.into());
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            for (index, &(name, _, entries)) in MENUS.iter().enumerate() {
                workspace.menu.show(index);
                let mut render = || {
                    ctx.run_ui(input.clone(), |ui| {
                        egui::Panel::top("test-title-bar")
                            .frame(egui::Frame::NONE)
                            .exact_size(super::super::TITLE_HEIGHT)
                            .show(ui, |ui| {
                                ui.set_height(super::super::TITLE_HEIGHT);
                                draw(&mut workspace, ui);
                            });
                    })
                };
                render().drop_without_applying_deltas();
                let frame = render();
                let bounds = |label: &str| {
                    frame
                        .shapes
                        .iter()
                        .filter_map(|item| {
                            let Shape::Text(text) = &item.shape else {
                                return None;
                            };
                            let rect = text.galley.rect.translate(text.pos.to_vec2());
                            if rect.top() < super::super::TITLE_HEIGHT
                                || text.galley.text() != label
                            {
                                return None;
                            }
                            assert!(
                                !text.galley.elided
                                    && screen
                                        .intersect(item.clip_rect)
                                        .expand(1.)
                                        .contains_rect(text.visual_bounding_rect()),
                                "{name} at {scale}: {label} {rect:?}"
                            );
                            Some(rect)
                        })
                        .next()
                        .unwrap_or_else(|| panic!("Missing {label} in {name} at {scale}"))
                };
                let roomy = size == crate::desktop::WINDOW_SIZE;
                let target = if roomy { 44. } else { theme::CONTROL_HEIGHT };
                let inset = f32::from(MENU_INSET) + target * 0.5;
                let top = bounds(entries.first().unwrap().0).center().y - inset;
                let bottom = bounds(entries.last().unwrap().0).center().y + inset;
                assert!(
                    top >= super::super::TITLE_HEIGHT - theme::ACTION_PADDING - 1.,
                    "{name} at {scale}: {top}"
                );
                assert!(
                    screen.bottom() - bottom >= theme::ACTION_PADDING,
                    "{name} at {scale}: {bottom}"
                );
                let mut previous = 0.;
                let mut headings = 0_usize;
                let first = bounds(entries.first().unwrap().0);
                assert!(sections::heading(entries[0].2).is_some());
                for &(label, _, action) in entries {
                    let item = bounds(label);
                    assert!(
                        (item.left() - first.left()).abs() <= 1.,
                        "{name} at {scale}: {label} {item:?} {first:?}"
                    );
                    let mut minimum = target;
                    if let Some(title) = sections::heading(action) {
                        let group = bounds(title);
                        assert!(
                            (item.center().y - group.center().y).abs() <= 1.,
                            "{name} at {scale}: {group:?} {item:?}"
                        );
                        assert!(
                            item.left() - group.right() >= 24.,
                            "{name} at {scale}: {title} {group:?} {item:?}"
                        );
                        if headings != 0 {
                            minimum += 24.;
                        }
                        headings += 1;
                    }
                    assert!(
                        item.center().y - previous >= minimum,
                        "{name} at {scale}: {label}"
                    );
                    previous = item.center().y;
                    let tinted = |point| {
                        frame.shapes.iter().any(|item| matches!(
                            &item.shape, Shape::Rect(rect)
                                if rect.fill == theme::palette(&ctx).title && rect.rect.contains(point)
                        ))
                    };
                    assert_eq!(
                        tinted(item.center()),
                        headings.is_multiple_of(2),
                        "{name} at {scale}: {label}"
                    );
                    if let Some(keys) = action.shortcut() {
                        let hint = ctx.format_shortcut(&keys).replace("Comma", ",");
                        if !action.enabled(&workspace) {
                            assert!(
                                !frame.shapes.iter().any(|item| matches!(
                                    &item.shape, Shape::Text(text) if text.galley.text() == hint
                                )),
                                "{name} at {scale}: unavailable {label} shows {hint}"
                            );
                            continue;
                        }
                        let shortcut = bounds(&hint);
                        assert!(
                            shortcut.left() - item.right() >= MENU_ACCELERATOR_GAP - 1.,
                            "{name} at {scale}: {label} {item:?} {shortcut:?}"
                        );
                        assert!((item.center().y - shortcut.center().y).abs() <= 1.);
                        assert_eq!(tinted(shortcut.center()), tinted(item.center()));
                    }
                }
                // The title bar also ends in a line. Count only the gaps between commands.
                let groups = frame
                    .shapes
                    .iter()
                    .filter(|item| {
                        let Shape::LineSegment {
                            points: [a, b],
                            stroke,
                        } = &item.shape
                        else {
                            return false;
                        };
                        stroke.color == theme::palette(&ctx).divider
                            && a.y == b.y
                            && first.bottom() < a.y
                            && a.y < previous
                            && a.distance(*b) > MENU_WIDTH * 0.8
                    })
                    .count();
                assert!(groups > 0, "Missing section boundaries for {name}");
                assert_eq!(groups + 1, headings, "Heading count for {name}");
                frame.drop_without_applying_deltas();
            }
        }
    }
}
