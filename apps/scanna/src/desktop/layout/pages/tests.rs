use super::*;
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use scanna::Page;

fn document(ctx: &Context) -> Workspace {
    let mut workspace = Workspace::empty();
    let pages = ["North", "South", "East", "West", "Center"]
        .map(|name| Page::from_image(image::DynamicImage::new_rgb8(48, 36), name.into()).unwrap());
    workspace.document.append(pages.into());
    workspace.document.assign_group(&[0, 2], "Receipts");
    workspace.select_group("Receipts", ctx);
    workspace
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn drag(workspace: &mut Workspace, ctx: &Context, scale: f32, from: f32, to: f32) {
    let mut frame = |events: Vec<Event>| {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180., 132.))),
            events,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let mut stride = 0.;
        let result = ctx.run_ui(input, |ui| {
            stride = TILE_WIDTH + ui.spacing().item_spacing.x;
            draw(workspace, ui, true);
        });
        let caption = result
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text().starts_with("1   ") => {
                    Some(text.visual_bounding_rect().center().y)
                }
                _ => None,
            });
        result.drop_without_applying_deltas();
        (stride, caption)
    };
    frame(vec![]);
    let (stride, y) = frame(vec![]);
    let point = |offset: f32| pos2(offset * stride, y.unwrap());
    let start = point(from);
    let target = point(to);
    frame(vec![Event::PointerMoved(start), pointer(start, true)]);
    frame(vec![Event::PointerMoved(target)]);
    frame(vec![pointer(target, false)]);
    assert!(workspace.edits.dragged.is_none());
}

fn names(workspace: &Workspace) -> Vec<&str> {
    workspace.document.pages().iter().map(Page::name).collect()
}

#[test]
fn dropping_a_marked_page_moves_the_group_before_or_after_the_target() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = document(&ctx);
            drag(&mut workspace, &ctx, scale, 2.5, 3.2);
            assert_eq!(
                names(&workspace),
                ["South", "North", "East", "West", "Center"]
            );
            assert_eq!(workspace.document.selection(), Some(1));
            assert_eq!(workspace.edits.marked, [1, 2].into());
            workspace.undo(&ctx);
            assert_eq!(
                names(&workspace),
                ["North", "South", "East", "West", "Center"]
            );
            assert_eq!(workspace.edits.marked, [0, 2].into());
            drag(&mut workspace, &ctx, scale, 0.5, 3.8);
            assert_eq!(
                names(&workspace),
                ["South", "West", "North", "East", "Center"]
            );
            assert_eq!(workspace.document.selection(), Some(2));
            assert_eq!(workspace.edits.marked, [2, 3].into());
            assert!(
                workspace
                    .output_selection()
                    .all(|page| page.group() == Some("Receipts"))
            );
            assert_eq!(workspace.edits.history.len(), 1);
            assert!(workspace.edits.future.is_empty());
        }
    }
}

#[test]
fn invalid_drops_are_inert_and_dragging_an_unmarked_page_moves_only_that_page() {
    let ctx = Context::default();
    let mut workspace = document(&ctx);
    drag(&mut workspace, &ctx, 1., 0.5, 2.8);
    drag(&mut workspace, &ctx, 1., 2.5, 5.5);
    assert!(workspace.edits.history.is_empty());
    assert_eq!(workspace.edits.marked, [0, 2].into());
    drag(&mut workspace, &ctx, 1., 4.5, 0.2);
    assert_eq!(
        names(&workspace),
        ["Center", "North", "South", "East", "West"]
    );
    assert_eq!(workspace.document.selection(), Some(0));
    assert!(workspace.edits.marked.is_empty());
    workspace.undo(&ctx);
    assert_eq!(workspace.edits.marked, [0, 2].into());
    assert_eq!(workspace.document.selection(), Some(0));
    assert_eq!(
        names(&workspace),
        ["North", "South", "East", "West", "Center"]
    );
}

#[test]
fn dragging_at_the_edge_reveals_offscreen_destinations_and_escape_cancels() {
    let ctx = Context::default();
    theme::configure(&ctx);
    for cancel in [false, true] {
        let mut workspace = document(&ctx);
        let pages = ["Six", "Seven", "Eight", "Nine", "Ten"].map(|name| {
            Page::from_image(image::DynamicImage::new_luma8(8, 8), name.into()).unwrap()
        });
        workspace.document.append(pages.into());
        workspace.select_group("Receipts", &ctx);
        let mut frame = |events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 130.))),
                events,
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| draw(&mut workspace, ui, true));
            let captions = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text().contains("   ") => Some((
                        text.galley.text().to_owned(),
                        text.visual_bounding_rect().center(),
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            output.drop_without_applying_deltas();
            captions
        };
        frame(vec![]);
        let initial = frame(vec![]);
        let start = initial
            .iter()
            .find(|(t, _)| t.starts_with("1   "))
            .unwrap()
            .1;
        assert!(initial.iter().all(|(t, _)| !t.starts_with("10   ")));
        let edge = pos2(1072., start.y);
        frame(vec![Event::PointerMoved(start), pointer(start, true)]);
        frame(vec![Event::PointerMoved(edge)]);
        for _ in 0..112 {
            frame(vec![]);
        }
        let visible = frame(vec![]);
        assert!(
            visible.iter().any(|(t, _)| t.starts_with("10   ")),
            "{visible:?}"
        );
        if cancel {
            frame(vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        frame(vec![pointer(edge, false)]);
        if cancel {
            assert_eq!(workspace.edits.marked, [0, 2].into());
            assert!(workspace.edits.history.is_empty());
        } else {
            assert_eq!(&names(&workspace)[7..], ["Ten", "North", "East"]);
            assert_eq!(workspace.edits.marked, [8, 9].into());
        }
    }
}

#[test]
fn shift_selection_keeps_the_first_page_across_clicks_and_reversal() {
    let ctx = Context::default();
    let mut w = document(&ctx);
    let shift = egui::Modifiers::SHIFT;
    w.mark(1, egui::Modifiers::NONE, &ctx);
    w.mark(3, shift, &ctx);
    assert_eq!(w.indices(), [1, 2, 3]);
    w.mark(4, shift, &ctx);
    assert_eq!(w.indices(), [1, 2, 3, 4]);
    assert_eq!(w.document.selection(), Some(4));
    w.mark(2, shift, &ctx);
    assert_eq!(w.indices(), [1, 2]);
    w.mark(0, shift, &ctx);
    assert_eq!(w.indices(), [0, 1]);
    w.mark(1, shift, &ctx);
    assert_eq!(w.output_pages().len(), 1);
    w.mark(3, egui::Modifiers::COMMAND, &ctx);
    assert_eq!(w.indices(), [1, 3]);
    w.mark(4, shift, &ctx);
    assert_eq!(w.indices(), [3, 4]);
    assert!(w.edits.history.is_empty());
    assert!(!w.dirty);
}

#[test]
fn shift_selection_after_undo_uses_the_restored_start_page() {
    let ctx = Context::default();
    let mut w = document(&ctx);
    let shift = egui::Modifiers::SHIFT;
    w.select(1, &ctx);
    w.mark(3, shift, &ctx);
    w.move_selected(scanna::PageMove::Later, &ctx);
    assert_eq!(w.indices(), [2, 3, 4]);
    w.mark(3, shift, &ctx);
    assert_eq!(w.indices(), [3, 4]);
    w.undo(&ctx);
    assert_eq!(w.document.selection(), Some(3));
    w.mark(4, shift, &ctx);
    assert_eq!(w.indices(), [1, 2, 3, 4]);
    w.select_group("Receipts", &ctx);
    w.mark(3, shift, &ctx);
    assert_eq!(w.indices(), [0, 1, 2, 3]);
    w.mark(5, shift, &ctx);
    assert_eq!(w.indices(), [0, 1, 2, 3]);
}

#[test]
fn long_group_captions_keep_the_page_name_on_the_second_line() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = document(&ctx);
            workspace.document.assign_group(
                &[0],
                "Invoices for the northern district, October and November",
            );
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(580., 132.))),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let result = ctx.run_ui(input, |ui| draw(&mut workspace, ui, true));
            let caption = result
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text().starts_with("1   Invoices") => {
                        Some(&text.galley)
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(caption.rows.len(), 2);
            assert_eq!(caption.rows[1].text(), "North");
            assert!(caption.rows[0].text().ends_with('…'));
            assert!(caption.size().y <= TILE_HEIGHT);
            result.drop_without_applying_deltas();
        }
    }
}

#[test]
fn the_source_and_area_count_fit_on_two_lines_at_fractional_scale() {
    let mut misaligned = Vec::new();
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = document(&ctx);
            workspace.select(1, &ctx);
            workspace.frame_book();
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(790., 132.))),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let frame = ctx.run_ui(input, |ui| draw(&mut workspace, ui, true));
            let bounds = |label: &str| {
                frame
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            assert!(clipped.clip_rect.contains_rect(rect));
                            Some(rect)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} at {scale}"))
            };
            let two = bounds("2   South\n2 areas");
            let one = bounds("4   West");
            assert!((two.center().y - one.center().y).abs() <= 1.);
            assert!(two.height() <= TILE_HEIGHT);
            let heading = bounds("Pages");
            let position = bounds("2");
            let count = bounds("of 5");
            assert!(heading.right() < position.left() && position.right() < count.left());
            let total = bounds("6 pages on export");
            let menu = bounds("Groups");
            let actions = bounds("Page actions");
            assert!(count.right() + theme::SECTION_SPACE < menu.left());
            for label in [heading, position, count, actions] {
                if (menu.center().y - label.center().y).abs() > 1. {
                    misaligned.push((appearance, scale, menu, label));
                }
            }
            assert!(menu.right() < total.left() && total.right() < actions.left());
            assert!((menu.center().y - total.center().y).abs() <= 1.);
            frame.drop_without_applying_deltas();
        }
    }
    assert!(misaligned.is_empty(), "{misaligned:?}");
}

#[test]
fn recorded_sides_and_crops_stay_aligned_below_group_and_scan_names() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = document(&ctx);
            let group = "Invoices for the northern district, October and November";
            workspace.document.assign_group(&[0], group);
            workspace
                .document
                .record_sides(&"1-4".parse().unwrap())
                .unwrap();
            workspace.document.select(0);
            workspace
                .document
                .page_mut()
                .unwrap()
                .set_areas(&Page::BOOK_SPREAD, scanna::AreaIndex(1))
                .unwrap();
            workspace.document.select(1);
            workspace.document.rotate(true);
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 132.))),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let output = ctx.run_ui(input, |ui| draw(&mut workspace, ui, true));
            let bounds = |prefix: &str, detail: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| {
                        let egui::Shape::Text(text) = &clipped.shape else {
                            return None;
                        };
                        if !text.galley.text().starts_with(prefix) {
                            return None;
                        }
                        assert_eq!(text.galley.rows.len(), 2);
                        assert_eq!(text.galley.rows[1].text(), detail);
                        let bounds = text.visual_bounding_rect();
                        assert!(clipped.clip_rect.contains_rect(bounds));
                        assert!(bounds.height() < TILE_HEIGHT);
                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                    })
                    .unwrap_or_else(|| panic!("Missing {prefix} at {scale}"))
            };
            let first = bounds("1   Invoices", "Front · 2 areas");
            let second = bounds("2   South", "Back");
            let third = bounds("3   Receipts", "Front · East");
            let stride = TILE_WIDTH + theme::SECTION_SPACE;
            let thumbnail = |index| {
                let texture = workspace.thumbnails[&index].id();
                output
                    .shapes
                    .iter()
                    .find(|clipped| clipped.shape.texture_id() == texture)
                    .unwrap_or_else(|| panic!("Missing thumbnail {index} at {scale}"))
                    .shape
                    .visual_bounding_rect()
            };
            let portrait = thumbnail(1);
            let landscape = thumbnail(2);
            for (image, size, caption) in [
                (portrait, vec2(24., 32.), second),
                (landscape, vec2(32., 24.), third),
            ] {
                assert!(
                    (image.size() - size).abs().max_elem() <= 1.,
                    "{scale} {image:?}"
                );
                assert!((image.center().y - caption.center().y).abs() <= 1.);
            }
            assert!((landscape.center().x - portrait.center().x - stride).abs() <= 1.);
            for (a, b) in [(first, second), (second, third)] {
                assert!(
                    (b.left() - a.left() - stride).abs() <= 1.,
                    "{scale} {a:?} {b:?}"
                );
                assert!((a.center().y - b.center().y).abs() <= 1.);
            }
            output.drop_without_applying_deltas();
        }
    }
}

#[test]
fn the_strip_stays_at_the_new_edge_then_allows_manual_scrolling() {
    use egui_kittest::{Harness, kittest::Queryable};

    for scale in [1., 1.25, 1.5, 2.] {
        for width in [568., 860.] {
            let mut view = Harness::builder()
                .with_size([width, 150.])
                .with_pixels_per_point(scale)
                .with_context_setup(theme::configure)
                .build_ui_state(
                    |ui, (workspace, bounds, select)| {
                        *bounds = ui.available_rect_before_wrap();
                        if let Some(index) = select.take() {
                            workspace.select(index, ui.ctx());
                        }
                        draw(workspace, ui, true);
                    },
                    (Workspace::empty(), Rect::NOTHING, None::<usize>),
                );
            let page = |n| {
                Page::from_image(image::DynamicImage::new_rgb8(48, 36), format!("Page {n}"))
                    .unwrap()
            };
            for batch in [1..=6, 7..=8] {
                let workspace = &mut view.state_mut().0;
                let pages = batch.map(page).collect();
                workspace.document.append(pages);
                workspace.edits.scroll_to_page = true;
                view.step();
            }
            let bounds = view.state().1;
            for _ in 0..4 {
                let selected = view.get_by_label("7   Page 7").rect();
                let last = view.get_by_label("8   Page 8").rect();
                if width == 568. {
                    assert!((selected.center().x - bounds.center().x).abs() <= 1.);
                } else {
                    assert!((last.right() - bounds.right()).abs() <= 1.);
                }
                view.step();
            }
            view.state_mut().2 = Some(7);
            view.step();
            let last = view.get_by_label("8   Page 8").rect();
            assert!((last.right() - bounds.right()).abs() <= 1.);
            view.state_mut().2 = Some(3);
            view.step();
            let tile = view.get_by_label("4   Page 4").rect();
            assert!((tile.center().x - bounds.center().x).abs() <= 1.);
            view.hover_at(tile.center());
            view.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                source: egui::MouseWheelSource::Wheel,
                delta: vec2(64., 0.),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            });
            view.run_steps(32);
            let moved = view.get_by_label("4   Page 4").rect();
            assert!(moved.left() > tile.left());
            view.step();
            assert_eq!(view.get_by_label("4   Page 4").rect(), moved);
            view.state_mut().2 = Some(0);
            view.step();
            let first = view.get_by_label("1   Page 1").rect();
            assert!((first.left() - bounds.left()).abs() <= 1.);
        }
    }
}
