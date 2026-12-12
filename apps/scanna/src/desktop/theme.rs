use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle,
};

pub(super) const TITLE: Color32 = Color32::from_rgb(18, 25, 37);
pub(super) const BACKGROUND: Color32 = Color32::from_rgb(19, 27, 40);
pub(super) const PANEL: Color32 = Color32::from_rgb(27, 37, 52);
pub(super) const SURFACE: Color32 = Color32::from_rgb(39, 53, 72);
pub(super) const BORDER: Color32 = Color32::from_rgb(56, 73, 94);
pub(super) const TEXT: Color32 = Color32::from_rgb(232, 239, 249);
pub(super) const MUTED: Color32 = Color32::from_rgb(166, 185, 205);
pub(super) const ACCENT: Color32 = Color32::from_rgb(132, 201, 255);
pub(super) const ACCENT_INK: Color32 = Color32::from_rgb(9, 38, 67);
pub(super) const ERROR: Color32 = Color32::from_rgb(255, 171, 159);
pub(super) const SUCCESS: Color32 = Color32::from_rgb(142, 223, 185);
pub(super) const PADDING: i8 = 16;
pub(super) const CONTROL_HEIGHT: f32 = 34.0;
const RADIUS: u8 = 5;

pub(super) fn configure(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.global_style_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = BACKGROUND;
        visuals.faint_bg_color = SURFACE;
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = Color32::from_rgb(44, 73, 107);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        visuals.widgets.inactive.weak_bg_fill = SURFACE;
        visuals.widgets.inactive.bg_fill = SURFACE;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(49, 68, 91);
        visuals.widgets.hovered.bg_fill = visuals.widgets.hovered.weak_bg_fill;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
        visuals.widgets.active.bg_fill = visuals.selection.bg_fill;
        visuals.widgets.active.weak_bg_fill = visuals.selection.bg_fill;
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.corner_radius = CornerRadius::same(RADIUS);
        }
        style.spacing.interact_size.y = 28.0;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        for (role, size) in [
            (TextStyle::Small, 12.0),
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Heading, 18.0),
        ] {
            style
                .text_styles
                .insert(role, FontId::new(size, FontFamily::Proportional));
        }
    });
}

pub(super) fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::same(PADDING))
}

pub(super) fn bar(vertical_margin: i8) -> egui::Frame {
    panel().inner_margin(Margin::symmetric(PADDING, vertical_margin))
}

pub(super) fn quiet(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).frame_when_inactive(false)
}

pub(super) fn button(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).min_size(egui::vec2(0.0, CONTROL_HEIGHT))
}

pub(super) fn primary(label: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).strong().color(ACCENT_INK))
        .fill(ACCENT)
        .stroke(Stroke::new(1.0, ACCENT))
        .corner_radius(RADIUS)
        .min_size(egui::vec2(0.0, CONTROL_HEIGHT))
}

pub(super) fn muted(label: impl Into<String>) -> RichText {
    RichText::new(label).color(MUTED)
}

pub(super) fn texture(
    ctx: &egui::Context,
    name: &str,
    image: &image::RgbaImage,
) -> egui::TextureHandle {
    ctx.load_texture(name, color_image(image), egui::TextureOptions::LINEAR)
}

pub(super) fn color_image(image: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    )
}
