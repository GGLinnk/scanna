//! Verify consent, keyboard access and spacing in the independent save window.

use super::{Browser, FileMode};
use crate::desktop::{Workspace, layout::tests::tool_labels, theme};
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};
use scanna::{ExportFormat, Page, ScanProfile};

const OPTION: &str = "Include group names in TIFF";

fn export() -> (Workspace, FileMode, Browser) {
    let mut workspace = Workspace::empty();
    let mut page = Page::from_image(image::DynamicImage::new_luma8(18, 8), "Test".into()).unwrap();
    page.set_group("Invoices");
    workspace.document.append(vec![page.clone()]);
    let mode = FileMode::Export(ExportFormat::Tiff, vec![page], None, Default::default());
    let browser = Browser {
        ready: true,
        directory: "folder".into(),
        name: "scan.tiff".into(),
        ..Default::default()
    };
    (workspace, mode, browser)
}

#[test]
fn disclosure_requires_a_fresh_choice_after_review_and_only_changes_the_export() {
    let (workspace, mode, browser) = export();
    let mut view = Harness::builder()
        .with_size([728., 424.])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, (workspace, mode, browser, saved)| {
                if !*saved {
                    *saved = browser.show(ui, mode, true, workspace).is_some();
                }
            },
            (workspace, mode, browser, false),
        );
    view.run();
    assert!(!view.state().2.keep_groups);
    view.get_by_label("File name");
    view.state_mut().2.replace = Some("folder/scan.tiff".into());
    view.get_by_label(OPTION).click();
    view.run();
    assert!(view.state().2.keep_groups);
    assert!(view.state().2.replace.is_none());
    view.state_mut().0.document.assign_group(&[0], "Receipts");
    view.run();
    assert!(!view.state().2.keep_groups);
    assert!(view.query_by_label(OPTION).is_none());
    view.key_press_modifiers(Modifiers::ALT, Key::U);
    view.run();
    assert!(!view.state().2.keep_groups);
    view.key_press_modifiers(Modifiers::ALT, Key::G);
    view.run();
    assert!(view.state().2.keep_groups);
    view.get_by_label("Save").click();
    view.run();
    assert!(view.state().3);
    assert_eq!(
        view.state_mut().1.tiff_pages().unwrap()[0].tiff_group(),
        Some("Receipts")
    );
    assert_eq!(view.state().0.document.pages()[0].tiff_group(), None);
}

#[test]
fn only_unprotected_tiff_outputs_with_group_names_offer_the_choice() {
    let (workspace, mut mode, _) = export();
    let pages = workspace.document.pages().to_vec();
    mode.tiff_pages().unwrap()[0].set_group("");
    assert!(mode.tiff_pages().is_none());
    let mut pdf = FileMode::Export(ExportFormat::Pdf, pages.clone(), None, Default::default());
    assert!(pdf.tiff_pages().is_none());
    let mut profile = ScanProfile::default();
    profile.batch.copies.push(ExportFormat::Tiff);
    let mut batch = FileMode::Batch(
        pages.clone(),
        Box::new(profile.clone()),
        String::new(),
        None,
    );
    assert!(batch.tiff_pages().is_some());
    let mut protected = FileMode::Batch(
        pages,
        Box::new(profile),
        String::new(),
        Some(Default::default()),
    );
    assert!(protected.tiff_pages().is_none());
}

#[test]
fn tiff_consent_stays_between_the_destination_and_the_actions() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [[500., 370.], [760., 494.]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let (workspace, mut mode, mut browser) = export();
                let mut draw = |ui: &mut egui::Ui| {
                    assert!(browser.show(ui, &mut mode, true, &workspace).is_none())
                };
                tool_labels(&context, scale, size, &mut draw);
                let labels = tool_labels(&context, scale, size, &mut draw);
                let check = labels[OPTION];
                let key = labels["Alt+G"];
                let notice = labels
                    .get("Anyone with the file can read them.")
                    .or_else(|| labels.get("Public in the file."))
                    .unwrap();
                assert!(check.right() < key.left() && key.right() < notice.left());
                assert!((check.center().y - key.center().y).abs() <= 1.);
                assert!((key.center().y - notice.center().y).abs() <= 1.);
                let name = labels["scan.tiff"];
                let summary = labels["TIFF  ·  1 page"];
                assert!(labels["File name"].right() < name.left() && name.right() < summary.left());
                assert!((name.center().y - summary.center().y).abs() <= 1.);
                assert!(name.bottom() < check.top());
                assert!(check.bottom() < labels["Save"].top());
            }
        }
    }
}
