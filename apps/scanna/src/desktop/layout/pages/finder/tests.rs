use super::*;
use crate::desktop::layout::tests::tool_labels;
use egui::{Context, Event, RawInput, Rect};
use scanna::Page;

fn document() -> Workspace {
    let mut w = Workspace::empty();
    let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Invoice".into()).unwrap();
    w.document.append(vec![page; 30]);
    w.document.assign_group(&[0, 3], "Café");
    w.document.assign_group(&[2], "CAFÉ");
    w.document.assign_group(&[1], "Tickets");
    for i in 4..30 {
        w.document.assign_group(&[i], &format!("Document {i}"));
    }
    w.select(1, &Context::default());
    w
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn frame(ctx: &Context, w: &mut Workspace, finder: &mut GroupFinder, events: Vec<Event>) -> bool {
    let mut closed = false;
    ctx.run_ui(
        RawInput {
            focused: true,
            events,
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(408., 290.),
            )),
            ..Default::default()
        },
        |ui| {
            closed |= finder.content(w, ui);
        },
    )
    .drop_without_applying_deltas();
    closed
}

#[test]
fn filter_matches_accents_and_arrows_choose_the_exact_group() {
    for (down, expected) in [(true, vec![2]), (false, vec![0, 3])] {
        let ctx = Context::default();
        let mut w = document();
        let mut finder = GroupFinder::default();
        assert!(!frame(&ctx, &mut w, &mut finder, vec![]));
        assert!(!frame(
            &ctx,
            &mut w,
            &mut finder,
            vec![Event::Text("AfÉ".into())]
        ));
        if down {
            assert!(!frame(&ctx, &mut w, &mut finder, vec![key(Key::ArrowDown)]));
        }
        assert_eq!(w.document.selection(), Some(1));
        assert!(frame(&ctx, &mut w, &mut finder, vec![key(Key::Enter)]));
        assert_eq!(w.indices(), expected);
        assert_eq!(w.document.selection(), Some(expected[0]));
        assert!(w.edits.history.is_empty());
    }
}

#[test]
fn a_missing_group_cannot_silently_select_other_pages() {
    let ctx = Context::default();
    let mut w = document();
    let mut finder = GroupFinder::default();
    frame(&ctx, &mut w, &mut finder, vec![]);
    assert_eq!(finder.chosen.as_deref(), Some("Café"));
    w.document.assign_group(&[0, 3], "");
    assert!(!frame(&ctx, &mut w, &mut finder, vec![key(Key::Enter)]));
    assert!(!w.select_group("Café", &ctx));
    assert_eq!(w.indices(), [1]);
    frame(
        &ctx,
        &mut w,
        &mut finder,
        vec![Event::Text("missing".into())],
    );
    assert!(!frame(&ctx, &mut w, &mut finder, vec![key(Key::Enter)]));
    assert_eq!(w.indices(), [1]);
    assert!(finder.chosen.is_none());
}

#[test]
fn the_group_name_page_count_and_actions_fit_both_themes() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut w = document();
            let mut finder = GroupFinder::default();
            let mut draw = |ui: &mut egui::Ui| assert!(!finder.content(&mut w, ui));
            tool_labels(&ctx, scale, FINDER_SIZE, &mut draw);
            let labels = tool_labels(&ctx, scale, FINDER_SIZE, &mut draw);
            for name in ["Café", "2 pages", "Find a group", "Select", "Cancel"] {
                assert!(
                    labels.contains_key(name),
                    "Missing {name} at {scale}. Visible {labels:?}"
                );
            }
            for [left, right] in [["Café", "2 pages"], ["Cancel", "Select"]] {
                assert!((labels[left].center().y - labels[right].center().y).abs() <= 1.);
                assert!(labels[left].right() < labels[right].left());
            }
            assert!(labels["Select"].top() > labels["2 pages"].bottom());
        }
    }
}

#[test]
fn clicking_a_name_then_selecting_applies_just_that_group() {
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut w = document();
    let mut finder = GroupFinder::default();
    let mut draw = |ui: &mut egui::Ui| assert!(!finder.content(&mut w, ui));
    tool_labels(&ctx, 1., FINDER_SIZE, &mut draw);
    let labels = tool_labels(&ctx, 1., FINDER_SIZE, &mut draw);
    for target in ["CAFÉ", "Select"] {
        let pos = labels[target].center();
        for pressed in [true, false] {
            let events = vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ];
            assert_eq!(
                frame(&ctx, &mut w, &mut finder, events),
                !pressed && target == "Select"
            );
        }
    }
    assert_eq!(w.indices(), [2]);
    assert_eq!(w.document.selection(), Some(2));
}
