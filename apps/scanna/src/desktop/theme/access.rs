//! Share the access-key spelling and font metrics between native menus and tools.

use super::{defaults::*, palette};
use eframe::egui::{
    self, Key, TextStyle,
    text::{ByteIndex, LayoutJob, LayoutSection},
};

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
    let format = egui::TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    let Some((start, letter)) = key.name().parse::<char>().ok().and_then(|letter| {
        label
            .char_indices()
            .find(|(_, ch)| ch.eq_ignore_ascii_case(&letter))
    }) else {
        return LayoutJob::single_section(label.to_owned(), format);
    };
    // LayoutJob::append merges identical neighbors, changing kerning when Alt toggles.
    let mut job = LayoutJob {
        text: label.to_owned(),
        ..Default::default()
    };
    let end = start + letter.len_utf8();
    for span in [0..start, start..end, end..label.len()] {
        if span.is_empty() {
            continue;
        }
        let mut style = format.clone();
        if span.start == start && visible && ui.is_enabled() {
            style.underline = egui::Stroke::new(LINE_WEIGHT, color);
        }
        job.sections.push(LayoutSection::new(
            ByteIndex(span.start)..ByteIndex(span.end),
            style,
        ));
    }
    job
}
