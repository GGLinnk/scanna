//! Style primary commands after egui has applied both the local and inherited enabled state.

use super::{Icon, Palette, access, defaults::*, emphasis, palette};
use eframe::egui::{self, Key, Stroke, Vec2, Widget, WidgetText};

pub(in crate::desktop) struct Primary<'a> {
    label: &'a str,
    colors: &'static Palette,
    key: Option<Key>,
    size: Vec2,
}

pub(in crate::desktop) fn primary<'a>(ui: &egui::Ui, label: &'a str) -> Primary<'a> {
    Primary {
        label,
        colors: palette(ui.ctx()),
        key: None,
        size: egui::vec2(0., CONTROL_HEIGHT),
    }
}

pub(in crate::desktop) fn primary_cue<'a>(ui: &egui::Ui, label: &'a str, key: Key) -> Primary<'a> {
    Primary {
        key: Some(key),
        ..primary(ui, label)
    }
}

impl Primary<'_> {
    pub(in crate::desktop) fn min_size(mut self, size: Vec2) -> Self {
        self.size = size;
        self
    }
}

impl Widget for Primary<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let colors = self.colors;
        let (ink, fill, border) = if ui.is_enabled() {
            (colors.accent_ink, colors.accent, colors.accent)
        } else {
            (colors.text, colors.surface, colors.border)
        };
        let text: WidgetText = match self.key {
            Some(key) => access::marked_heading(ui, self.label, key, ink).into(),
            None => emphasis(self.label).color(ink).into(),
        };
        let button = match self.label {
            "Scan" => egui::Button::new((Icon::Scan.atom(), text)),
            "Export" => egui::Button::new((Icon::Save.atom(), text)),
            _ => egui::Button::new(text),
        };
        button
            .fill(fill)
            .stroke(Stroke::new(LINE_WEIGHT, border))
            .corner_radius(RADIUS)
            .min_size(self.size)
            .ui(ui)
    }
}
