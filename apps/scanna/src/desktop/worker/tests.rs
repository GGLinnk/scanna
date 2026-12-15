use super::{Outcome, Worker, mpsc};
use scanna::{Acquisition, Page, ScannerError};

fn worker() -> (Worker, mpsc::Sender<Outcome>, mpsc::Sender<Page>) {
    let (sender, result) = mpsc::channel();
    let (pages, incoming) = mpsc::channel();
    let worker = Worker {
        label: "Scanning",
        result: Some(result),
        scan_preview: Default::default(),
        review: Default::default(),
        side_texture: None,
        side_canvas: Default::default(),
        recent: Default::default(),
        incoming,
    };
    (worker, sender, pages)
}

#[test]
fn inspecting_sides_keeps_the_document_selection_while_the_feeder_advances() {
    use crate::desktop::{MIN_WINDOW_SIZE, Workspace, layout, theme};
    use eframe::egui::{self, Key, Modifiers};
    use egui_kittest::{Harness, kittest::Queryable};
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let (mut worker, _sender, pages) = worker();
        let mut workspace = Workspace::empty();
        workspace.document.append(vec![page(9), page(10)]);
        let original = workspace.document.selection();
        for index in 1..=6 {
            pages.send(page(index)).unwrap();
        }
        let mut view = Harness::builder()
            .with_context_setup(theme::configure)
            .with_size(MIN_WINDOW_SIZE)
            .with_pixels_per_point(1.5)
            .build_ui_state(
                |ui, workspace| {
                    layout::handle_menu(workspace, ui.ctx());
                    layout::draw(workspace, ui);
                },
                workspace,
            );
        view.ctx.set_theme(appearance);
        worker.receive_pages(&view.ctx);
        view.state_mut().worker = Some(worker);
        view.run_steps(4);
        let live = view.get_by_label("Live preview").rect();
        let tile = view.get_by_label("Inspect side 6").rect();
        assert!(
            tile.right() + theme::SECTION_SPACE <= live.left(),
            "{tile:?} {live:?}"
        );
        view.get_by_label("Inspect side 4").click();
        view.run_steps(4);
        assert_eq!(view.state().reviewed_side(), scanna::PageNumber::new(4));
        view.key_press(Key::F6);
        view.run_steps(4);
        assert!(view.get_by_label("Side number").is_focused());
        view.event(egui::Event::Text("1".into()));
        view.key_press(Key::Enter);
        view.run_steps(4);
        assert_eq!(view.state().reviewed_side(), scanna::PageNumber::new(1));
        view.get_by_label("+").click();
        view.run_steps(4);
        let ctx = view.ctx.clone();
        let before = view
            .state()
            .worker
            .as_ref()
            .unwrap()
            .side_texture
            .as_ref()
            .unwrap()
            .id();
        pages.send(page(7)).unwrap();
        view.state_mut()
            .worker
            .as_mut()
            .unwrap()
            .receive_pages(&ctx);
        view.run_steps(4);
        assert_eq!(
            view.state()
                .worker
                .as_ref()
                .unwrap()
                .side_texture
                .as_ref()
                .unwrap()
                .id(),
            before
        );
        assert_eq!(view.get_by_label("Live preview").rect(), live);
        view.get_by_label("Live preview").click();
        view.run_steps(4);
        assert_eq!(view.state().reviewed_side(), None);
        view.key_press_modifiers(Modifiers::COMMAND | Modifiers::CTRL, Key::Home);
        view.run_steps(4);
        assert_eq!(view.state().reviewed_side(), scanna::PageNumber::new(1));
        view.key_press(Key::PageDown);
        view.run_steps(4);
        assert_eq!(view.state().reviewed_side(), scanna::PageNumber::new(2));
        view.key_press_modifiers(Modifiers::COMMAND | Modifiers::CTRL, Key::B);
        view.run_steps(4);
        assert_eq!(view.state().reviewed_side(), None);
        assert!(view.state().show_scan_preview);
        view.key_press_modifiers(Modifiers::COMMAND | Modifiers::CTRL, Key::L);
        view.run_steps(4);
        assert!(!view.state().show_scan_preview);
        assert_eq!(view.get_by_label("Live preview").rect(), live);
        view.get_by_label("Live preview").click();
        view.run_steps(4);
        assert!(view.state().show_scan_preview);
        assert_eq!(view.state().document.selection(), original);
        assert_eq!(view.state().document.pages().len(), 2);
    }
}

fn page(index: usize) -> Page {
    Page::from_image(image::DynamicImage::new_luma8(8, 8), index.to_string()).unwrap()
}

#[test]
fn a_lost_worker_keeps_evicted_thumbnails_and_the_last_incoming_page_in_order() {
    let (mut worker, result, incoming) = worker();
    let ctx = eframe::egui::Context::default();
    for index in 1..=5 {
        assert_eq!(worker.received(), 0);
        incoming.send(page(index)).unwrap();
    }
    worker.receive_pages(&ctx);
    assert_eq!(worker.recent.len(), 4);
    assert_eq!(worker.received(), 5);
    assert!(worker.poll().is_none());
    worker.inspect(scanna::PageNumber::from_index(0), &ctx);
    assert_eq!(
        worker.recent.keys().copied().collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    let first = worker.side_texture.as_ref().unwrap().id();
    incoming.send(page(6)).unwrap();
    worker.receive_pages(&ctx);
    assert_eq!(worker.side_texture.as_ref().unwrap().id(), first);
    assert_eq!(worker.review.selection().unwrap().index(), 0);
    worker.inspect(None, &ctx);
    assert!(worker.side_texture.is_none());
    assert_eq!(
        worker.recent.keys().copied().collect::<Vec<_>>(),
        [2, 3, 4, 5]
    );
    incoming.send(page(7)).unwrap();
    drop(result);
    let Some(Outcome::Scanned {
        preview: false,
        copies: None,
        result: Ok(report),
    }) = worker.poll()
    else {
        panic!("Expected an interrupted scan with completed pages");
    };
    assert!(matches!(report.issue, Some(ScannerError::Interrupted)));
    let names: Vec<_> = report.batch.pages.iter().map(Page::name).collect();
    assert_eq!(names, ["1", "2", "3", "4", "5", "6", "7"]);
    assert!(worker.poll().is_none());
}

#[test]
fn normal_completion_releases_the_backup_without_duplicating_pages() {
    let (mut worker, result, incoming) = worker();
    let mut report = Acquisition::default();
    let scan = page(1);
    incoming.send(scan.clone()).unwrap();
    worker.receive_pages(&eframe::egui::Context::default());
    report.batch.pages.push(scan);
    result
        .send(Outcome::Scanned {
            preview: false,
            copies: None,
            result: Ok(report),
        })
        .unwrap();
    drop(result);
    let Some(Outcome::Scanned {
        result: Ok(report), ..
    }) = worker.poll()
    else {
        panic!("Expected a completed scan");
    };
    assert!(report.issue.is_none());
    assert_eq!(report.batch.pages.len(), 1);
    assert_eq!(worker.received(), 0);
    assert!(worker.poll().is_none());
}

#[test]
fn disconnection_without_a_completed_page_cannot_invent_a_scan() {
    let (mut worker, result, _incoming) = worker();
    drop(result);
    assert!(matches!(worker.poll(), Some(Outcome::Interrupted)));
    assert!(worker.poll().is_none());
}
