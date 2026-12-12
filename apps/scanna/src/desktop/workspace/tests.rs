use crate::{
    document::{ExportFormat, ImportBatch, Page, PaperFormat},
    scanner::{Acquisition, Control, Scanner, Source, Values},
};
use eframe::egui;
use image::{DynamicImage, GenericImageView, Rgb, RgbImage};

use super::Workspace;

fn scan_result(width: u32, height: u32) -> Acquisition {
    let pixels = RgbImage::from_fn(width, height, |x, y| Rgb([x as u8, y as u8, 0]));
    let page = Page::from_image(DynamicImage::ImageRgb8(pixels), "Scanner test".into()).unwrap();
    Acquisition {
        batch: ImportBatch {
            pages: vec![page],
            failures: Vec::new(),
        },
        canceled: false,
        issue: None,
    }
}

fn flatbed() -> Workspace {
    let mut workspace = Workspace::empty();
    workspace.scanner.devices.push(Scanner {
        id: "test".into(),
        label: "Test scanner".into(),
    });
    workspace.found_sources(Ok(vec![Source {
        id: "bed".into(),
        label: "Flatbed".into(),
        feeder: false,
        resolution: Some(Control {
            current: 192,
            values: Values::List(vec![96, 192]),
        }),
        color: None,
        brightness: None,
        contrast: None,
    }]));
    workspace
}

#[test]
fn bed_crop_survives_overview_refresh_and_applies_to_the_high_resolution_export() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.set_paper_format(PaperFormat::A5);
    workspace.finished_scan(true, Ok(scan_result(80, 60)), &ctx);
    assert!(workspace.document.pages().is_empty());
    workspace.set_crop([0.25, 0.0, 0.75, 0.5]);
    workspace.scan_settings_changed();
    assert!(workspace.scanner.refresh_at.is_some());
    workspace.finished_scan(true, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(workspace.scanner.crop, [0.25, 0.0, 0.75, 0.5]);

    workspace.finished_scan(false, Ok(scan_result(160, 120)), &ctx);
    assert!(!workspace.show_scan_preview);
    assert_eq!(workspace.paper_format(), PaperFormat::A5);
    let page = workspace.document.page().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("crop.png");
    ExportFormat::Png
        .write(std::slice::from_ref(page), &path)
        .unwrap();
    let output = image::open(path).unwrap();
    assert_eq!(output.dimensions(), (80, 60));
    assert_eq!(output.get_pixel(0, 0).0, [40, 0, 0, 255]);

    workspace.set_crop([0.0, 0.0, 1.0, 1.0]);
    assert_eq!(workspace.document.page().unwrap().dimensions(), [160, 120]);
    workspace.show_scanner_preview(true);
    assert_eq!(workspace.scanner.crop, [0.25, 0.0, 0.75, 0.5]);
    workspace.select(0, &ctx);
    assert!(!workspace.show_scan_preview);
}

#[test]
fn canceled_preview_and_source_changes_preserve_only_valid_bed_images() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.finished_scan(true, Ok(scan_result(64, 32)), &ctx);
    let confirmed = workspace.scanner.preview_texture().unwrap().id();
    let mut canceled = scan_result(32, 16);
    canceled.canceled = true;
    workspace.finished_scan(true, Ok(canceled), &ctx);
    assert_eq!(workspace.scanner.preview_texture().unwrap().id(), confirmed);
    assert!(workspace.document.pages().is_empty());
    workspace.scanner.sources[0].feeder = true;
    workspace.scan_settings_changed();
    assert!(workspace.scanner.refresh_at.is_none());
    workspace.select_source(0);
    assert!(workspace.scanner.preview_texture().is_none());
    assert_eq!(workspace.scanner.crop, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn flatbed_series_waits_after_each_page_and_preserves_its_framing() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    workspace.set_paper_format(PaperFormat::A5);
    workspace.set_crop([0.25, 0.0, 0.75, 0.5]);
    assert!(workspace.scanner.begin_series());
    workspace.finished_scan(false, Ok(scan_result(80, 60)), &ctx);
    assert_eq!(workspace.scanner.series_pages(), Some(1));
    assert!(workspace.worker.is_none());
    assert!(workspace.scanner.refresh_at.is_none());

    workspace.show_scanner_preview(true);
    workspace.set_paper_format(PaperFormat::Original);
    workspace.scanner.settings[0] = Some(96);
    assert_eq!(
        workspace.scanner.request(false).unwrap().resolution,
        Some(192)
    );
    assert!(workspace.scanner.request(true).is_none());
    workspace.finished_scan(false, Ok(scan_result(160, 120)), &ctx);
    let second = workspace.document.page().unwrap();
    assert_eq!(second.paper_format(), PaperFormat::A5);
    assert_eq!(second.dimensions(), [80, 60]);
    assert_eq!(workspace.scanner.series_pages(), Some(2));

    workspace.finish_series();
    assert_eq!(workspace.scanner.series_pages(), None);
    assert_eq!(workspace.document.pages().len(), 2);
}

#[test]
fn canceling_a_series_keeps_finished_pages_and_releases_the_settings() {
    let ctx = egui::Context::default();
    let mut workspace = flatbed();
    assert!(workspace.scanner.begin_series());
    workspace.finished_scan(false, Ok(scan_result(32, 24)), &ctx);
    workspace.scanner.cancel = Some(std::sync::Arc::default());
    workspace.cancel_scan();
    workspace.finished_scan(false, Ok(scan_result(32, 24)), &ctx);
    assert_eq!(workspace.scanner.series_pages(), None);
    assert_eq!(workspace.document.pages().len(), 2);
    assert!(workspace.scanner.cancel.is_none());
    assert!(workspace.scanner.can_start_series());

    workspace.scanner.sources[0].feeder = true;
    assert!(!workspace.scanner.begin_series());
}
