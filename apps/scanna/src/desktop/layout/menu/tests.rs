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
fn access_keys_and_accelerators_are_unique_within_their_scope() {
    let mut keys = std::collections::HashSet::new();
    let mut shortcuts = Vec::new();
    for (heading, key, entries) in MENUS {
        assert!(keys.insert(key) && heading.to_uppercase().contains(key.name()));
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
