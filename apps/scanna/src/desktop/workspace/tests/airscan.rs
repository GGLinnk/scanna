//! AirScan selection and saved settings across changes in services and source modes.

use super::{Control, Scanner, Source, Values, Workspace};
use crate::desktop::{MIN_WINDOW_SIZE, layout, theme};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use scanna::{DuplexBack, ScanArea, ScanProfile};

fn mode(id: &str, name: &str, dpi: i32, color: i32) -> Source {
    let choice = |current| {
        Some(Control {
            current,
            values: Values::List(vec![current]),
        })
    };
    Source {
        id: id.into(),
        label: name.into(),
        feeder: true,
        duplex: true,
        resolution: choice(dpi),
        color: choice(color),
        brightness: None,
        contrast: None,
    }
}

#[test]
fn the_panel_restores_the_matching_mode_and_keeps_the_feeder_limit_and_rectangle() {
    let device = Scanner::airscan("https://scanner.local").unwrap();
    let rgb = mode("duplex", "Duplex · RGB · 300 DPI", 300, 3);
    let gray = mode("duplex-2", "Duplex · Gray · 600 DPI", 600, 2);
    let mut request = gray.request(&device, gray.defaults(), false).unwrap();
    request.source_id = rgb.id.clone();
    request.page_limit = Some(4);
    request.area = Some(ScanArea {
        left: 5.,
        top: 6.,
        width: 100.,
        height: 70.,
    });
    let mut workspace = Workspace::empty();
    workspace.scanner.select_device(device);
    workspace.preferences.pending = Some(ScanProfile {
        request: Some(request.clone()),
        ..Default::default()
    });
    workspace.found_sources(Ok(vec![rgb, gray]));
    request.source_id = "duplex-2".into();
    assert_eq!(workspace.scanner.request(false).as_ref(), Some(&request));
    let mut view = Harness::builder()
        .with_size(MIN_WINDOW_SIZE)
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(|ui, workspace| layout::draw(workspace, ui), workspace);
    view.run();
    view.get_by_label("Turn backs").click();
    view.run();
    assert_eq!(view.state().duplex_back(), DuplexBack::Rotate180);
    assert_eq!(view.state().scanner.request(false).as_ref(), Some(&request));
    view.state_mut().select_source(0);
    view.run();
    let restored = view.state().scanner.request(false).unwrap();
    assert_eq!(restored.color, Some(3));
    assert_eq!(restored.resolution, Some(300));
    assert_eq!(view.state().duplex_back(), DuplexBack::AsScanned);
    assert_eq!(restored.page_limit, None);
    assert_eq!(restored.area, None);
}

#[test]
fn the_panel_reports_an_obsolete_pair_before_capture() {
    let device = Scanner::airscan("https://scanner.local").unwrap();
    let rgb = mode("duplex", "Duplex · RGB · 300 DPI", 300, 3);
    let mut request = rgb.request(&device, rgb.defaults(), false).unwrap();
    request.resolution = Some(600);
    let mut workspace = Workspace::empty();
    workspace.scanner.select_device(device);
    workspace.preferences.pending = Some(ScanProfile {
        request: Some(request),
        ..Default::default()
    });
    workspace.found_sources(Ok(vec![rgb]));
    assert!(
        workspace
            .scanner
            .status
            .text
            .contains("Saved source unavailable")
    );
    assert!(!workspace.busy());
    assert!(workspace.scanner.request(false).is_none());
    assert!(workspace.scanner.request(true).is_none());
    assert!(!workspace.scanner.begin_feeder());
    assert!(!workspace.scanner.begin_series());
    assert!(workspace.preferences.pending.is_some());
}

#[test]
fn successive_searches_reconcile_endpoints_without_changing_the_capture() {
    let saved = Scanner::airscan("https://saved.local").unwrap();
    let old = Scanner::airscan("http://old.local").unwrap();
    let mut device = Scanner::airscan("https://current.local").unwrap();
    let mut workspace = Workspace::empty();
    workspace
        .preferences
        .store
        .network
        .push("https://saved.local".into());
    workspace.scanner.select_device(Scanner::sample());
    workspace.found_network(Ok(vec![old, device.clone(), saved.clone()]));
    assert_eq!(workspace.scanner.devices.len(), 4);
    workspace.scanner.select_device(device.clone());
    workspace.found_sources(Ok(vec![mode("duplex", "Duplex · RGB · 300 DPI", 300, 3)]));
    workspace.scanner.page_limit = 4;
    let request = workspace.scanner.request(false).unwrap();
    device.label = "Reception".into();
    workspace.found_network(Ok(vec![device.clone()]));
    assert_eq!(workspace.scanner.devices.len(), 3);
    assert_eq!(
        workspace.scanner.selected_device().unwrap().label,
        "Reception"
    );
    assert_eq!(workspace.scanner.request(false).as_ref(), Some(&request));
    workspace.found_network(Err(Scanner::airscan("invalid").unwrap_err().into()));
    assert_eq!(workspace.scanner.request(false).as_ref(), Some(&request));
    let devices = workspace.include_network(Ok(Vec::new())).unwrap();
    assert_eq!(devices.len(), 3);
    for expected in [device, saved, Scanner::sample()] {
        assert!(devices.iter().any(|d| d.id == expected.id));
    }
}

#[test]
fn a_withdrawn_scanner_leaves_the_first_available_choice_ready_for_explicit_selection() {
    use egui::accesskit::Role;
    let mut workspace = Workspace::empty();
    workspace.receive_test_scan(&egui::Context::default());
    let scanner = Scanner::airscan("https://old.local").unwrap();
    let replacement = Scanner::airscan("https://new.local").unwrap();
    workspace.found_network(Ok(vec![scanner.clone()]));
    assert!(workspace.scanner.selected_device().is_none());
    workspace.scanner.devices.insert(0, Scanner::sample());
    workspace.scanner.select_device(scanner.clone());
    workspace.found_sources(Ok(vec![mode("duplex", "Duplex · RGB · 300 DPI", 300, 3)]));
    assert!(workspace.scanner.request(false).is_some());
    workspace.found_network(Ok(vec![replacement]));
    assert_eq!(workspace.scanner.missing.as_ref(), Some(&scanner.id));
    assert!(workspace.scanner.selected_device().is_none());
    assert!(workspace.scanner.sources.is_empty());
    assert!(workspace.scanner.request(false).is_none());
    let mut view = Harness::builder()
        .with_size(MIN_WINDOW_SIZE)
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(|ui, workspace| layout::draw(workspace, ui), workspace);
    view.run();
    view.get_by_label("Scanner offline. Choose another device.");
    view.get_by_role_and_label(Role::ComboBox, "Scanner")
        .click();
    view.run();
    view.get_by_label_contains("new.local");
    view.get_by_label("Sample scanner").click();
    // Source discovery repaints until the application consumes the worker result.
    view.run_steps(3);
    assert!(view.state().scanner_worker.is_some());
    assert_eq!(
        view.state().scanner.selected_device().unwrap().id,
        Scanner::sample().id
    );
    assert!(view.state().scanner.missing.is_none());
    assert_eq!(view.state().document.pages().len(), 1);
}

#[test]
fn a_missing_profile_scanner_never_redirects_capture_to_the_first_device() {
    let mut workspace = Workspace::empty();
    let ctx = egui::Context::default();
    let scanner = Scanner::airscan("https://offline.local").unwrap();
    let source = mode("duplex", "Duplex · RGB · 300 DPI", 300, 3);
    let request = source.request(&scanner, source.defaults(), false).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    workspace.preferences.config = Some(path.clone());
    workspace.preferences.name = "Receipts".into();
    let regions = vec![[0.0, 0.1, 0.9, 1.0]];
    workspace.preferences.pending = Some(ScanProfile {
        request: Some(request.clone()),
        regions: regions.clone(),
        ..Default::default()
    });
    workspace.found_scanners(Ok(vec![Scanner::sample()]), &ctx);
    assert!(workspace.scanner_worker.is_none());
    assert!(workspace.scanner.selected_device().is_none());
    workspace.scanner.options.group = "February".into();
    workspace.save_profile();
    let store = scanna::ProfileStore::load(&path).unwrap();
    let saved = &store.profiles["Receipts"];
    assert_eq!(saved.group, "February");
    assert_eq!(saved.request.as_ref(), Some(&request));
    assert_eq!(saved.regions, regions);
    assert!(workspace.scanner.request(false).is_none());
    workspace.choose_scanner(0, &ctx);
    assert_eq!(
        workspace.scanner.selected_device().unwrap().id,
        Scanner::sample().id
    );
    assert!(workspace.preferences.pending.is_none());
}

#[test]
fn the_color_menu_shows_and_retains_the_selected_airscan_precision() {
    use egui::accesskit::Role;
    use scanna::scanner::{AIRSCAN_GRAY16, AIRSCAN_RGB48};

    for scale in [1., 1.25, 1.5, 2.] {
        let device = Scanner::airscan("https://scanner.local").unwrap();
        let mut source = mode("duplex", "Duplex", 600, 3);
        source.color.as_mut().unwrap().values =
            Values::List(vec![3, 2, AIRSCAN_RGB48, AIRSCAN_GRAY16]);
        let mut workspace = Workspace::empty();
        workspace.scanner.select_device(device.clone());
        workspace.found_sources(Ok(vec![source.clone()]));
        let mut view = Harness::builder()
            .with_size(MIN_WINDOW_SIZE)
            .with_pixels_per_point(scale)
            .with_context_setup(theme::configure)
            .build_ui_state(|ui, workspace| layout::draw(workspace, ui), workspace);
        view.run();
        for (code, option, caption) in [
            (AIRSCAN_RGB48, "RGB (16-bit)", "RGB 16-bit"),
            (AIRSCAN_GRAY16, "Grayscale (16-bit)", "Gray 16-bit"),
        ] {
            view.get_by_role_and_label(Role::ComboBox, "Color mode")
                .click();
            view.run();
            view.get_by_label(option).click();
            view.run();
            for (name, caption) in [("Color mode", caption), ("Resolution", "600 DPI")] {
                let field = view.get_by_role_and_label(Role::ComboBox, name).rect();
                let text = view
                    .output()
                    .shapes
                    .iter()
                    .find_map(|clipped| {
                        let egui::Shape::Text(text) = &clipped.shape else {
                            return None;
                        };
                        (text.galley.text() == caption).then_some((text, clipped.clip_rect))
                    })
                    .unwrap_or_else(|| panic!("Missing {caption} at scale {scale}"));
                let bounds = text.0.visual_bounding_rect();
                assert!(
                    !text.0.galley.elided
                        && field.contains_rect(bounds)
                        && text.1.contains_rect(bounds),
                    "{caption} at {scale} {field:?} {bounds:?}, clip {:?}, elided {}",
                    text.1,
                    text.0.galley.elided
                );
            }
            let profile = view.state().scanner.profile();
            let request = profile.request.as_ref().unwrap();
            assert_eq!(request.color, Some(code));
            assert_eq!(request.resolution, Some(600));
            let mut restored = Workspace::empty();
            restored.scanner.select_device(device.clone());
            restored.preferences.pending =
                Some(serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap());
            restored.found_sources(Ok(vec![source.clone()]));
            assert_eq!(restored.scanner.request(false).as_ref(), Some(request));
        }
    }
}

#[test]
fn a_change_of_precision_explains_how_to_review_the_received_pages() {
    let mismatch = scanna::scanner::AirScanModeMismatch {
        page: 2,
        requested_mode: scanna::scanner::AIRSCAN_RGB48,
        bits_per_channel: 8,
        has_color_channels: true,
    };
    let error = scanna::ScannerError::Network(mismatch.into());
    let status = crate::desktop::workspace::Status::scan_failure(&error, 2, Some(true), None);
    assert!(!status.success);
    assert!(
        status.text.contains("Unexpected scan format") && status.text.contains("2 pages"),
        "{}",
        status.text
    );
    let details = status.details.join(" ");
    assert_eq!(details.matches("Page 2 arrived as 8-bit RGB").count(), 1);
    assert_eq!(
        details
            .matches("The requested mode was RGB (16-bit).")
            .count(),
        1
    );
    assert!(status.guidance.contains("color mode"));
}

#[test]
fn choosing_the_first_remaining_source_is_explicit_and_never_starts_a_scan() {
    use egui::{Key, Modifiers, accesskit::Role};
    use egui_kittest::kittest::NodeT;

    for scale in [1., 1.25, 1.5, 2.] {
        let device = Scanner::sample();
        let sources = scanna::scanner::sources(&device).unwrap();
        let mut workspace = Workspace::empty();
        workspace.receive_test_scan(&egui::Context::default());
        workspace.scanner.select_device(device.clone());
        let mut request = sources[0]
            .request(&device, sources[0].defaults(), false)
            .unwrap();
        request.resolution = Some(600);
        workspace.preferences.pending = Some(ScanProfile {
            request: Some(request),
            ..Default::default()
        });
        workspace.found_sources(Ok(sources));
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
        view.get_by_label_contains("Saved source unavailable");
        assert!(view.state().scanner.status.text.contains("600 DPI"));
        let result = &view.state().status.text;
        assert!(!result.is_empty());
        view.get_by_role_and_label(Role::Status, result.as_str());
        view.state_mut().status = Default::default();
        view.run();
        view.get_by_role_and_label(Role::Status, "Waiting for source selection");
        for name in ["Scan series", "Preview scan"] {
            assert!(
                view.get_by_label(name).accesskit_node().is_disabled(),
                "{name}"
            );
        }
        let source = view.get_by_role_and_label(Role::ComboBox, "Source");
        assert!(!source.accesskit_node().is_disabled());
        assert!(source.rect().bottom() < view.get_by_label("Group").rect().top());
        for command in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
            view.key_press_modifiers(command | Modifiers::CTRL, Key::N);
            view.run();
            assert!(!view.state().busy());
            assert!(view.state().scanner.request(false).is_none());
        }
        view.get_by_role_and_label(Role::ComboBox, "Source").click();
        view.run();
        view.get_by_label("Flatbed").click();
        view.run();
        assert!(
            view.query_by_label_contains("Saved source unavailable")
                .is_none()
        );
        assert!(view.state().preferences.pending.is_none());
        view.get_by_role_and_label(Role::Status, "Ready");
        assert_eq!(
            view.state().scanner.request(false).unwrap().resolution,
            Some(150)
        );
        assert!(view.state().scanner.request(true).is_some());
        assert!(
            !view
                .get_by_label("Scan series")
                .accesskit_node()
                .is_disabled()
        );
        assert_eq!(view.state().document.pages().len(), 1);
        assert!(!view.state().busy());
    }
}

#[test]
fn a_refresh_preserves_the_original_profile_until_the_saved_mode_returns() {
    let device = Scanner::airscan("https://scanner.local").unwrap();
    let gray = mode(
        "duplex",
        "Duplex · Gray 16 · 450 DPI",
        450,
        scanna::scanner::AIRSCAN_GRAY16,
    );
    let rgb = mode("duplex", "Duplex · RGB · 300 DPI", 300, 3);
    let mut workspace = Workspace::empty();
    workspace.scanner.select_device(device);
    workspace.found_sources(Ok(vec![gray.clone()]));
    workspace.scanner.page_limit = 4;
    workspace.scanner.area = Some(ScanArea {
        left: 2.,
        top: 3.,
        width: 25.,
        height: 45.,
    });
    workspace.scanner.use_regions(vec![[0.1, 0.2, 0.9, 0.7]], 0);
    assert!(workspace.set_duplex_back(DuplexBack::Rotate180));
    assert!(workspace.set_skip_blank_backs(true));
    let before = workspace.scanner.profile();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    workspace.preferences.config = Some(path.clone());
    workspace.preferences.name = "Receipts".into();
    workspace.remember_source();
    workspace.scanner.unload_sources();
    workspace.found_sources(Ok(vec![rgb.clone()]));
    workspace.scanner.options.group = "May".into();
    workspace.save_profile();
    let store = scanna::ProfileStore::load(&path).unwrap();
    let saved = &store.profiles["Receipts"];
    assert_eq!(saved.group, "May");
    assert_eq!(saved.request, before.request);
    assert_eq!(saved.regions, before.regions);
    assert!(workspace.scanner.request(false).is_none());
    workspace.remember_source();
    workspace.scanner.unload_sources();
    workspace.found_sources(Ok(Vec::new()));
    assert!(workspace.scanner.request(false).is_none());
    let mut returned = gray;
    returned.id = "duplex-2".into();
    workspace.found_sources(Ok(vec![rgb, returned]));
    let mut expected = before.request.unwrap();
    expected.source_id = "duplex-2".into();
    assert_eq!(workspace.scanner.request(false), Some(expected));
    assert_eq!(workspace.scanner.profile().regions, before.regions);
    assert_eq!(workspace.scanner.options.group, "May");
    assert_eq!(workspace.duplex_back(), DuplexBack::Rotate180);
    assert!(workspace.skips_blank_backs());
    assert!(workspace.preferences.pending.is_none());
    workspace.select_source(0);
    assert_eq!(workspace.duplex_back(), DuplexBack::AsScanned);
    assert!(!workspace.skips_blank_backs());
    assert!(workspace.scanner.profile().regions.is_empty());
}
