//! Keep JPEG XL independent of the 8-bit JPEG policy applied to PDF pages.

use super::{alt_shortcut, defaults::*, theme};
use eframe::egui::{self, Key};
use scanna::ExportSettings;

pub(super) fn shortcut(ui: &egui::Ui) -> Option<Key> {
    [Key::Q, Key::X, Key::J]
        .into_iter()
        .find(|&key| alt_shortcut(ui, key))
}

pub(super) fn show(ui: &mut egui::Ui, settings: &mut ExportSettings, key: Option<Key>) {
    ui.push_id("jpeg-xl", |ui| {
        jpeg_xl(ui, &mut settings.jpeg_xl_quality, key);
    });
    theme::separate_sections(ui);
    ui.push_id("pdf-jpeg", |ui| {
        jpeg(ui, &mut settings.jpeg_quality, key == Some(Key::J));
    });
}

fn slider(ui: &mut egui::Ui, title: &str, key: Option<Key>, level: &mut u8) -> egui::Response {
    theme::action_row(ui, |ui| {
        let label = if let Some(key) = key {
            ui.label(theme::caption(ui, title, key))
        } else {
            ui.label(title)
        };
        ui.add_space((QUALITY_CAPTION - label.rect.width()).max(0.));
        ui.spacing_mut().slider_width = QUALITY_WIDTH;
        theme::slider(ui, egui::Slider::new(level, ExportSettings::QUALITY_RANGE))
            .labelled_by(label.id)
    })
    .inner
}

fn jpeg_xl(ui: &mut egui::Ui, value: &mut Option<u8>, key: Option<Key>) {
    ui.horizontal(|ui| {
        ui.label(theme::emphasis("JPEG XL"));
    });
    if key == Some(Key::X) {
        *value = None;
    }
    let lossless = ExportSettings::LOSSLESS_JPEG_XL_QUALITY;
    let mut level = value.unwrap_or(lossless);
    let control = slider(ui, "JPEG XL quality", Some(Key::Q), &mut level);
    if control.changed() {
        *value = (level != lossless).then_some(level);
    }
    let restore = ui
        .horizontal(|ui| {
            if level == lossless {
                ui.label(theme::muted(
                    "Lossless at 100. Lower levels discard detail.",
                ));
                false
            } else {
                ui.label("Lossy compression");
                ui.add_space(theme::SECTION_SPACE);
                ui.link(theme::caption(ui, "Restore lossless JPEG XL", Key::X))
                    .clicked()
            }
        })
        .inner;
    if restore {
        *value = None;
    }
    if restore || matches!(key, Some(Key::Q | Key::X)) {
        control.request_focus();
        control.scroll_to_me(Some(egui::Align::Center));
    }
    ui.label(theme::muted(
        "All levels preserve transparency and bit depth.",
    ));
}

fn jpeg(ui: &mut egui::Ui, value: &mut Option<u8>, toggle: bool) {
    ui.label(theme::emphasis("PDF and JPEG quality"));
    let mut enabled = value.is_some();
    let checkbox = ui
        .horizontal(|ui| ui.checkbox(&mut enabled, theme::cue(ui, RECOMPRESS, Key::J)))
        .inner;
    if checkbox.changed() || toggle {
        *value = value
            .is_none()
            .then_some(ExportSettings::DEFAULT_JPEG_QUALITY);
    }
    if toggle {
        checkbox.request_focus();
        checkbox.scroll_to_me(Some(egui::Align::Center));
    }
    if let Some(level) = value {
        slider(ui, "JPEG quality", None, level);
        ui.label(theme::muted(
            "Even at 100, JPEG reduces 16-bit pages to 8 bits.",
        ));
    } else {
        ui.label(theme::muted(
            "PDF keeps grayscale and 16-bit detail without loss.",
        ));
        ui.label(theme::muted("Original JPEGs are reused when possible."));
    }
}
