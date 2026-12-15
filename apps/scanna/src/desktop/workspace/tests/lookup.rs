//! Check source recovery with a retained page and no access to a physical scanner.

use super::Workspace;
use crate::desktop::{MIN_WINDOW_SIZE, WINDOW_SIZE, layout, theme};
use eframe::egui::{self, Key, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use scanna::{Scanner, ScannerError};

#[test]
fn an_expired_source_lookup_keeps_the_device_and_page_for_an_explicit_retry() {
    for scale in [1., 1.25, 1.5, 2.] {
        let device = Scanner::sample();
        let mut workspace = Workspace::empty();
        workspace.receive_test_scan(&egui::Context::default());
        workspace.scanner.select_device(device.clone());
        let mut view = Harness::builder()
            .with_size(MIN_WINDOW_SIZE)
            .with_pixels_per_point(scale)
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, workspace| {
                    layout::handle_menu(workspace, ui.ctx());
                    layout::draw(workspace, ui);
                },
                workspace,
            );
        view.run();
        let fields = |view: &Harness<Workspace>| {
            ["Scanner", "Source"]
                .map(|name| view.get_by_role_and_label(Role::ComboBox, name).rect())
        };
        let before = fields(&view);
        view.state_mut()
            .found_sources(Err(ScannerError::SaneQueryTimeout {
                action: "read the scan sources",
            }));
        view.run();
        assert_eq!(before, fields(&view));
        let message = "The scanner did not respond in time.\nCheck the connection and choose Reload scan sources.\nActivate for scanner details.";
        view.get_by_role_and_label(Role::Button, message).focus();
        view.step();
        assert!(
            view.get_by_role_and_label(Role::Button, message)
                .is_focused()
        );
        assert_eq!(before, fields(&view));
        assert!(
            view.get_by_label("Scan series")
                .accesskit_node()
                .is_disabled()
        );
        view.get_by_label("Reload scan sources").focus();
        view.step();
        view.key_press(Key::Enter);
        view.step();
        assert_eq!(
            view.state().scanner.selected_device().unwrap().id,
            device.id
        );
        assert!(view.state().busy());
        assert!(view.state().active_scan().is_none());
        assert_eq!(view.state().document().pages().len(), 1);
    }
}

#[test]
fn recovering_a_duplex_feeder_keeps_the_scanner_controls_in_place() {
    let device = Scanner::sample();
    let feeder = scanna::scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.duplex)
        .unwrap();
    for size in [MIN_WINDOW_SIZE, WINDOW_SIZE] {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut workspace = Workspace::empty();
            workspace.scanner.select_device(device.clone());
            workspace.found_sources(Err(ScannerError::SaneQueryTimeout {
                action: "read the scan sources",
            }));
            let mut view = Harness::builder()
                .with_size(size)
                .with_pixels_per_point(scale)
                .with_context_setup(theme::configure)
                .build_ui_state(|ui, workspace| layout::draw(workspace, ui), workspace);
            let controls = |view: &Harness<Workspace>| {
                [
                    view.get_by_role_and_label(Role::Button, "Refresh").rect(),
                    view.get_by_role_and_label(Role::ComboBox, "Scanner").rect(),
                    view.get_by_role_and_label(Role::ComboBox, "Source").rect(),
                ]
            };
            view.run();
            let failed = controls(&view);
            view.state_mut().found_sources(Ok(vec![feeder.clone()]));
            view.run();
            view.get_by_label("Skip blank backs");
            assert_eq!(failed, controls(&view), "{size:?} at {scale}");
        }
    }
}

#[test]
fn discovery_timeouts_point_to_refresh_without_offering_a_source_retry() {
    let mut workspace = Workspace::empty();
    workspace.found_scanners(
        Err(ScannerError::SaneQueryTimeout {
            action: "list SANE scanners",
        }),
        &egui::Context::default(),
    );
    let mut view = Harness::builder()
        .with_size(MIN_WINDOW_SIZE)
        .with_context_setup(theme::configure)
        .build_ui_state(|ui, workspace| layout::draw(workspace, ui), workspace);
    view.run();
    view.get_by_role_and_label(Role::Status, "Scanner discovery failed.");
    view.get_by_label_contains("Check the connection and choose Refresh.");
    assert!(view.query_by_label("Reload scan sources").is_none());
    assert!(!view.state().busy());
}
