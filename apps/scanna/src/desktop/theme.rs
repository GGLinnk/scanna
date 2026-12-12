mod icon;
pub(super) use icon::Icon;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle,
};

pub(super) struct Palette {
    pub title: Color32,
    pub background: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub error: Color32,
    pub success: Color32,
}

const DARK: Palette = Palette {
    title: Color32::from_rgb(18, 25, 37),
    background: Color32::from_rgb(19, 27, 40),
    panel: Color32::from_rgb(27, 37, 52),
    surface: Color32::from_rgb(39, 53, 72),
    border: Color32::from_rgb(56, 73, 94),
    text: Color32::from_rgb(232, 239, 249),
    muted: Color32::from_rgb(166, 185, 205),
    accent: Color32::from_rgb(132, 201, 255),
    accent_ink: Color32::from_rgb(9, 38, 67),
    error: Color32::from_rgb(255, 171, 159),
    success: Color32::from_rgb(142, 223, 185),
};

const LIGHT: Palette = Palette {
    title: Color32::from_rgb(245, 248, 253),
    background: Color32::from_rgb(229, 236, 245),
    panel: Color32::from_rgb(255, 255, 255),
    surface: Color32::from_rgb(233, 239, 247),
    border: Color32::from_rgb(177, 193, 212),
    text: Color32::from_rgb(21, 33, 50),
    muted: Color32::from_rgb(67, 87, 111),
    accent: Color32::from_rgb(14, 89, 161),
    accent_ink: Color32::from_rgb(255, 255, 255),
    error: Color32::from_rgb(172, 37, 32),
    success: Color32::from_rgb(9, 107, 70),
};

pub(super) fn palette(ctx: &egui::Context) -> &'static Palette {
    match ctx.theme() {
        egui::Theme::Light => &LIGHT,
        egui::Theme::Dark => &DARK,
    }
}

pub(super) const PADDING: i8 = 16;
pub(super) const CONTROL_HEIGHT: f32 = 34.0;
const RADIUS: u8 = 5;

pub(super) fn configure(ctx: &egui::Context) {
    for (theme, colors) in [(egui::Theme::Light, &LIGHT), (egui::Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| {
            let visuals = &mut style.visuals;
            visuals.weak_text_color = Some(colors.muted);
            visuals.panel_fill = colors.background;
            visuals.window_fill = colors.panel;
            visuals.extreme_bg_color = colors.background;
            visuals.faint_bg_color = colors.surface;
            visuals.override_text_color = Some(colors.text);
            visuals.selection.bg_fill = if visuals.dark_mode {
                Color32::from_rgb(44, 73, 107)
            } else {
                Color32::from_rgb(205, 228, 251)
            };
            visuals.selection.stroke = Stroke::new(1.0, colors.accent);
            visuals.widgets.inactive.weak_bg_fill = colors.surface;
            visuals.widgets.inactive.bg_fill = colors.surface;
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, colors.border);
            visuals.widgets.hovered.weak_bg_fill = if visuals.dark_mode {
                Color32::from_rgb(49, 68, 91)
            } else {
                Color32::from_rgb(216, 232, 248)
            };
            visuals.widgets.hovered.bg_fill = visuals.widgets.hovered.weak_bg_fill;
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, colors.accent);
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
}

pub(super) fn panel(ctx: &egui::Context) -> egui::Frame {
    let colors = palette(ctx);
    egui::Frame::new()
        .fill(colors.panel)
        .inner_margin(Margin::same(PADDING))
}

pub(super) fn bar(ctx: &egui::Context, vertical_margin: i8) -> egui::Frame {
    panel(ctx).inner_margin(Margin::symmetric(PADDING, vertical_margin))
}

pub(super) fn quiet(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).frame_when_inactive(false)
}

pub(super) fn button(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).min_size(egui::vec2(0.0, CONTROL_HEIGHT))
}

pub(super) fn primary(ui: &egui::Ui, label: &str) -> egui::Button<'static> {
    let colors = palette(ui.ctx());
    let text = RichText::new(label).strong().color(colors.accent_ink);
    let button = match label {
        "Scan" => egui::Button::new((Icon::Scan.atom(), text)),
        "Export" => egui::Button::new((Icon::Save.atom(), text)),
        _ => egui::Button::new(text),
    };
    button
        .fill(colors.accent)
        .stroke(Stroke::new(1.0, colors.accent))
        .corner_radius(RADIUS)
        .min_size(egui::vec2(0.0, CONTROL_HEIGHT))
}

pub(super) fn tool(icon: Icon, label: &str) -> egui::Button<'_> {
    egui::Button::new((icon.atom(), label)).frame_when_inactive(false)
}

pub(super) fn tab(ui: &mut egui::Ui, active: bool, label: &str) -> egui::Response {
    let colors = palette(ui.ctx());
    let text = RichText::new(label).color(if active { colors.accent } else { colors.muted });
    let tab = ui.add(
        egui::Button::new(text)
            .selected(active)
            .frame_when_inactive(false),
    );
    if active {
        ui.painter().hline(
            tab.rect.x_range(),
            tab.rect.bottom(),
            Stroke::new(2., colors.accent),
        );
    }
    tab
}

pub(super) fn muted(label: impl Into<String>) -> RichText {
    RichText::new(label).weak()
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
