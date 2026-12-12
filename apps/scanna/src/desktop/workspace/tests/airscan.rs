//! The saved physical source can predate the scanner's separate resolution modes.

use super::{Control, Scanner, Source, Values, Workspace};
use crate::desktop::{MIN_WINDOW_SIZE, layout, theme};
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
    workspace.scanner.devices.push(device);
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
    workspace.scanner.devices.push(device);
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
}
