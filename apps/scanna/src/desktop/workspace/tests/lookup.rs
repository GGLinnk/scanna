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
fn retrying_a_flatbed_keeps_the_active_crop_and_later_paper_and_group_edits() {
    let mut workspace = super::flatbed();
    let regions = scanna::Page::BOOK_SPREAD.to_vec();
    let sources = workspace.scanner.sources.clone();
    workspace.set_areas(true, regions.clone(), 1);
    workspace.scanner.capture_limit = 3;
    workspace.scanner.options.interval_seconds = 12;
    let request = workspace.scanner.request(false).unwrap();

    workspace.remember_source();
    workspace.scanner.unload_sources();
    workspace.found_sources(Err(ScannerError::SaneQueryTimeout {
        action: "read the scan sources",
    }));
    assert!(workspace.scanner.request(false).is_none());
    assert!(workspace.scanner.request(true).is_none());
    assert!(!workspace.scanner.begin_series());
    workspace.set_paper_format(scanna::PaperFormat::A5);
    workspace.scanner.options.group = "February".into();
    workspace.remember_source();
    workspace.scanner.unload_sources();
    workspace.found_sources(Ok(Vec::new()));
    assert!(workspace.scanner.source_pending());
    workspace.found_sources(Ok(sources));

    assert!(!workspace.scanner.source_pending());
    assert_eq!(workspace.scanner.request(false), Some(request));
    assert_eq!(workspace.scanner.region, 1);
    assert_eq!(workspace.scanner.crop, regions[1]);
    assert_eq!(workspace.scanner.options.regions, regions);
    assert_eq!(workspace.paper_format(), scanna::PaperFormat::A5);
    assert!(workspace.scanner.begin_series());
    let session = workspace.series().unwrap();
    assert_eq!(session.profile().group, "February");
    assert_eq!(session.profile().interval_seconds, 12);
    assert_eq!(session.profile().paper, scanna::PaperFormat::A5);
    assert_eq!(session.profile().regions, regions);
}

#[test]
fn a_missing_duplex_mode_keeps_the_group_and_actions_fixed_until_an_explicit_choice() {
    for size in [MIN_WINDOW_SIZE, WINDOW_SIZE] {
        for scale in [1., 1.25, 1.5, 2.] {
            let device = Scanner::sample();
            let sources = scanna::scanner::sources(&device).unwrap();
            let flatbed = sources
                .iter()
                .find(|source| !source.feeder)
                .unwrap()
                .clone();
            let mut workspace = Workspace::empty();
            workspace.receive_test_scan(&egui::Context::default());
            workspace.scanner.select_device(device);
            workspace.found_sources(Ok(sources));
            assert!(workspace.configure_feeder_series("duplex", 2, None));
            assert!(workspace.set_skip_blank_backs(true));
            assert!(workspace.set_duplex_back(scanna::DuplexBack::Rotate180));
            workspace.scanner.page_limit = 6;
            let mut view = Harness::builder()
                .with_size(size)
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
            let positions = |view: &Harness<Workspace>| {
                [
                    view.get_by_role_and_label(Role::ComboBox, "Scanner").rect(),
                    view.get_by_role_and_label(Role::ComboBox, "Source").rect(),
                    view.get_by_label("Group").rect(),
                    view.get_by_label("Turn backs").rect(),
                    view.get_by_label("Skip blank backs").rect(),
                    view.get_by_role_and_label(Role::Button, "Repeat").rect(),
                ]
            };
            let confirmed = positions(&view);
            view.state_mut().remember_source();
            view.state_mut().scanner.unload_sources();
            view.state_mut()
                .found_sources(Err(ScannerError::SaneQueryTimeout {
                    action: "read the scan sources",
                }));
            view.run();
            assert_eq!(confirmed, positions(&view));
            view.state_mut().found_sources(Ok(vec![flatbed]));
            view.run();
            assert_eq!(confirmed, positions(&view));
            for control in ["Repeat", "Turn backs", "Skip blank backs"] {
                assert!(
                    view.get_by_label(control).accesskit_node().is_disabled(),
                    "{control}"
                );
            }
            assert!(view.state().scanner.request(false).is_none());
            assert!(view.state().scanner.request(true).is_none());
            assert!(!view.state_mut().scanner.begin_feeder());
            assert!(!view.state_mut().scanner.begin_series());
            let message = view.state().scanner.status.text.clone();
            assert!(message.contains("Saved source unavailable"));
            view.get_by_role_and_label(Role::Button, &message).focus();
            view.step();
            view.key_press(Key::Escape);
            view.step();
            assert_eq!(confirmed, positions(&view));
            assert!(
                view.get_by_role_and_label(Role::Button, &message)
                    .is_focused()
            );
            view.get_by_label("Group").click();
            view.run();
            view.get_by_label("Group").type_text("Archive");
            view.run();
            assert_eq!(view.state().scanner.options.group, "Archive");
            view.get_by_role_and_label(Role::ComboBox, "Source").click();
            view.run();
            view.get_by_label("Flatbed").click();
            view.run();
            let scanner = &view.state().scanner;
            assert!(!scanner.source_pending());
            assert!(scanner.can_start_series());
            assert_eq!(scanner.page_limit, 0);
            assert!(!view.state().skips_blank_backs());
            assert_eq!(view.state().duplex_back(), scanna::DuplexBack::AsScanned);
            assert_eq!(scanner.options.group, "Archive");
            assert_eq!(view.state().document().pages().len(), 1);
            assert!(!view.state().busy());
        }
    }
}

#[test]
fn deleting_the_active_profile_during_a_retry_does_not_authorize_another_mode() {
    let mut workspace = super::flatbed();
    let directory = tempfile::tempdir().unwrap();
    workspace.preferences.config = Some(directory.path().join("profiles.json"));
    workspace.preferences.name = "Invoices".into();
    workspace.save_profile();
    assert_eq!(
        workspace.preferences.store.active.as_deref(),
        Some("Invoices")
    );
    let original = workspace.scanner.sources.clone();
    workspace.remember_source();
    workspace.scanner.unload_sources();
    workspace.delete_profile("Invoices");
    assert!(workspace.preferences.store.profiles.is_empty());
    let mut replacement = original[0].clone();
    replacement.id = "different".into();
    workspace.found_sources(Ok(vec![replacement]));
    assert!(workspace.scanner.needs_source_choice());
    assert!(workspace.scanner.request(false).is_none());
    workspace.found_sources(Ok(original));
    assert!(workspace.scanner.request(false).is_some());
    assert!(workspace.preferences.store.profiles.is_empty());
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
