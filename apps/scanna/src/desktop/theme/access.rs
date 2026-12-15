//! Share the access-key spelling and font metrics between native menus and tools.

use super::{defaults::*, palette};
use eframe::egui::{self, Key, TextStyle, text::LayoutJob};

fn alt(ui: &egui::Ui) -> bool {
    ui.input(|input| input.modifiers == egui::Modifiers::ALT)
}

pub(in crate::desktop) fn cue(ui: &egui::Ui, label: &str, key: Key) -> LayoutJob {
    mnemonic(ui, label, key, alt(ui))
}

pub(in crate::desktop) fn caption(ui: &egui::Ui, label: &str, key: Key) -> LayoutJob {
    marked(
        ui,
        label,
        key,
        alt(ui),
        TextStyle::Body.resolve(ui.style()),
        palette(ui.ctx()).text,
    )
}

pub(in crate::desktop) fn heading(ui: &egui::Ui, label: &str, key: Key) -> LayoutJob {
    let font = egui::FontId::new(READING, egui::FontFamily::Name(SEMIBOLD.into()));
    marked(ui, label, key, alt(ui), font, palette(ui.ctx()).text)
}

pub(in crate::desktop) fn primary_cue(
    ui: &egui::Ui,
    label: &str,
    key: Key,
) -> egui::Button<'static> {
    let font = egui::FontId::new(READING, egui::FontFamily::Name(SEMIBOLD.into()));
    let name = marked(ui, label, key, alt(ui), font, palette(ui.ctx()).accent_ink);
    super::primary_style(ui, egui::Button::new(name))
}

pub(in crate::desktop) fn mnemonic(
    ui: &egui::Ui,
    label: &str,
    key: Key,
    visible: bool,
) -> LayoutJob {
    let colors = palette(ui.ctx());
    let color = if ui.is_enabled() {
        colors.text
    } else {
        colors.muted
    };
    marked(
        ui,
        label,
        key,
        visible,
        TextStyle::Button.resolve(ui.style()),
        color,
    )
}

fn marked(
    ui: &egui::Ui,
    label: &str,
    key: Key,
    visible: bool,
    font_id: egui::FontId,
    color: egui::Color32,
) -> LayoutJob {
    let mut format = egui::TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    let mut text = LayoutJob::default();
    // Keep the same runs with Alt up or down so kerning and hit targets cannot change.
    if let Ok(key) = key.name().parse::<char>()
        && let Some(index) = label.find(|letter: char| letter.eq_ignore_ascii_case(&key))
    {
        let (prefix, rest) = label.split_at(index);
        let (letter, suffix) = rest.split_at(key.len_utf8());
        text.append(prefix, 0., format.clone());
        if visible && ui.is_enabled() {
            format.underline = egui::Stroke::new(LINE_WEIGHT, color);
        }
        text.append(letter, 0., format.clone());
        format.underline = egui::Stroke::NONE;
        text.append(suffix, 0., format);
    } else {
        text.append(label, 0., format);
    }
    text
}
