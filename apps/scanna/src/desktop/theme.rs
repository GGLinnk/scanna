mod access;
mod defaults;
mod feedback;
pub(super) use access::{caption, cue, heading, mnemonic};
mod primary;
pub(super) use feedback::{dismiss_info, feedback, field_issue, info};
pub(super) use primary::{primary, primary_cue};
mod icon;
mod spacing;
mod typography;
use defaults::*;
pub(super) use defaults::{
    ACTION_PADDING, CLOSE_HOVER, CLOSE_INK, CONTROL_HEIGHT, FIELD_HEIGHT, ITEM_SPACE, PADDING,
    SECTION_SPACE,
};
pub(super) use icon::Icon;
pub(super) use spacing::{
    action_row, group_boundary, separate_groups, separate_sections, separate_tools,
};
pub(super) use typography::emphasis;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

pub(super) struct Palette {
    pub title: Color32,
    pub background: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub error: Color32,
    pub success: Color32,
}

pub(super) fn palette(ctx: &egui::Context) -> &'static Palette {
    match ctx.theme() {
        egui::Theme::Light => &LIGHT,
        egui::Theme::Dark => &DARK,
    }
}

pub(super) fn configure(ctx: &egui::Context) {
    typography::install(ctx);
    for (theme, colors) in [(egui::Theme::Light, &LIGHT), (egui::Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| {
            let visuals = &mut style.visuals;
            visuals.weak_text_color = Some(colors.muted);
            visuals.hyperlink_color = colors.accent;
            visuals.indent_has_left_vline = false;
            style.spacing.indent_ends_with_horizontal_line = false;
            visuals.disabled_alpha = DISABLED_OPACITY;
            visuals.panel_fill = colors.background;
            visuals.widgets.noninteractive.bg_stroke = Stroke::new(LINE_WEIGHT, colors.divider);
            visuals.widgets.inactive.fg_stroke.color = colors.text;
            visuals.widgets.noninteractive.fg_stroke.color = colors.text;
            visuals.window_fill = colors.panel;
            visuals.extreme_bg_color = colors.background;
            visuals.faint_bg_color = colors.surface;
            visuals.override_text_color = Some(colors.text);
            visuals.selection.bg_fill = if visuals.dark_mode {
                SELECTED_DARK
            } else {
                SELECTED_LIGHT
            };
            visuals.selection.stroke = Stroke::new(LINE_WEIGHT, colors.accent);
            visuals.widgets.inactive.weak_bg_fill = colors.surface;
            visuals.widgets.inactive.bg_fill = colors.surface;
            visuals.widgets.inactive.bg_stroke = Stroke::new(LINE_WEIGHT, colors.border);
            visuals.widgets.hovered.weak_bg_fill = if visuals.dark_mode {
                HOVER_DARK
            } else {
                HOVER_LIGHT
            };
            visuals.widgets.hovered.bg_fill = visuals.widgets.hovered.weak_bg_fill;
            visuals.widgets.hovered.bg_stroke = Stroke::new(LINE_WEIGHT, colors.accent);
            visuals.widgets.active.bg_fill = visuals.selection.bg_fill;
            visuals.widgets.active.weak_bg_fill = visuals.selection.bg_fill;
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
            ] {
                widget.corner_radius = CornerRadius::same(RADIUS);
            }
            // A fading popup blends its labels with the fields underneath.
            style.animation_time = 0.;
            style.spacing.interact_size.y = FIELD_HEIGHT;
            style.spacing.item_spacing = egui::vec2(SECTION_SPACE, ITEM_SPACE);
            style.spacing.button_padding = egui::vec2(SECTION_SPACE, ACTION_PADDING);
            style.spacing.scroll = egui::style::ScrollStyle {
                foreground_color: true,
                floating_width: ACTION_PADDING,
                dormant_background_opacity: 0.,
                dormant_handle_opacity: SCROLL_REST_OPACITY,
                ..egui::style::ScrollStyle::thin()
            };
            typography::configure(style);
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

pub(super) fn menu_list(ui: &mut egui::Ui) {
    ui.set_min_width(MENU_LIST_WIDTH);
    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT;
    ui.spacing_mut().button_padding.x = SECTION_SPACE + ACTION_PADDING;
}

pub(super) fn label_width(ui: &egui::Ui, label: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE)
        .size()
        .x
        .ceil()
}

pub(super) fn button_width(ui: &egui::Ui, label: &str) -> f32 {
    label_width(ui, label) + ui.spacing().button_padding.x * 2. + ui.spacing().item_spacing.x
}

/// Give the rail a control outline color without darkening adjacent fields.
pub(super) fn slider(ui: &mut egui::Ui, control: egui::Slider<'_>) -> egui::Response {
    ui.scope(|ui| {
        let colors = palette(ui.ctx());
        ui.spacing_mut().slider_rail_height = SLIDER_RAIL_HEIGHT;
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.bg_fill = colors.border;
        widgets.inactive.fg_stroke = Stroke::new(INDICATOR_WEIGHT, colors.text);
        widgets.active.bg_fill = colors.panel;
        widgets.active.fg_stroke = Stroke::new(INDICATOR_WEIGHT, colors.accent);
        ui.add(control)
    })
    .inner
}

pub(super) fn field(value: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(value).align(egui::Align2::LEFT_CENTER)
}

pub(super) fn quiet<'a>(label: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    egui::Button::new(label).frame_when_inactive(false)
}

pub(super) fn button(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).min_size(egui::vec2(0.0, CONTROL_HEIGHT))
}

pub(super) fn tool<'a>(icon: Icon, label: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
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
            Stroke::new(INDICATOR_WEIGHT, colors.accent),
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

// Build the texture directly from the channels retained by the document.
pub(super) fn display_image(image: &image::DynamicImage) -> egui::ColorImage {
    use image::DynamicImage::*;
    let size = [image.width() as usize, image.height() as usize];
    match image {
        ImageLuma8(gray) => egui::ColorImage::from_gray(size, gray.as_raw()),
        ImageRgb8(rgb) => egui::ColorImage::from_rgb(size, rgb.as_raw()),
        ImageRgba8(rgba) => color_image(rgba),
        ImageLumaA8(gray) => egui::ColorImage::new(
            size,
            gray.pixels()
                .map(|pixel| {
                    let [value, alpha] = pixel.0;
                    Color32::from_rgba_unmultiplied(value, value, value, alpha)
                })
                .collect(),
        ),
        _ => color_image(&image.to_rgba8()),
    }
}

pub(super) fn color_image(image: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Rgba;

    #[test]
    fn textures_match_the_unmultiplied_rgba_reference() {
        use image::{DynamicImage, Rgba, RgbaImage};
        let source = DynamicImage::ImageRgba8(RgbaImage::from_fn(256, 256, |x, y| {
            Rgba([x as u8, y as u8, 173, y as u8])
        }));
        for image in [
            DynamicImage::ImageLuma8(source.to_luma8()),
            DynamicImage::ImageLumaA8(source.to_luma_alpha8()),
            DynamicImage::ImageRgb8(source.to_rgb8()),
            source,
        ] {
            let actual = display_image(&image);
            let expected = color_image(&image.to_rgba8());
            assert_eq!(actual.resolution(), expected.resolution());
            assert!(actual.pixels() == expected.pixels(), "{:?}", image.color());
        }
    }

    fn contrast(foreground: Color32, background: Color32) -> f32 {
        let luminance = |color| {
            let linear = Rgba::from(color);
            0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
        };
        let text = luminance(foreground);
        let surface = luminance(background);
        (text.max(surface) + 0.05) / (text.min(surface) + 0.05)
    }

    #[test]
    fn slider_rails_contrast_with_all_surfaces_without_tinting_neighboring_controls() {
        let ctx = egui::Context::default();
        configure(&ctx);
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(mode);
            let mut value = 50;
            let frame = ctx.run_ui(egui::RawInput::default(), |ui| {
                let fill = ui.visuals().widgets.inactive.bg_fill;
                slider(ui, egui::Slider::new(&mut value, 1..=100));
                assert_eq!(fill, ui.visuals().widgets.inactive.bg_fill);
            });
            let rail = frame
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.rect.width() > 60. && rect.rect.height() == SLIDER_RAIL_HEIGHT =>
                    {
                        Some(rect.fill)
                    }
                    _ => None,
                })
                .expect("visible slider track");
            let colors = palette(&ctx);
            for surface in [colors.panel, colors.background, colors.surface] {
                assert!(contrast(rail, surface) >= 3., "{mode:?} on {surface:?}");
            }
            frame.drop_without_applying_deltas();
        }
    }

    #[test]
    fn popup_labels_are_opaque_from_the_first_visible_frame() {
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = egui::Context::default();
            ctx.set_theme(mode);
            configure(&ctx);
            let mut visible = false;
            for _ in 0..3 {
                ctx.run_ui(Default::default(), |ui| {
                    let anchor = ui.button("Existing groups");
                    egui::Popup::from_response(&anchor).show(|ui| {
                        if ui.is_visible() && !ui.is_sizing_pass() {
                            assert_eq!(ui.opacity(), 1.);
                            assert_eq!(ui.visuals().window_fill().a(), u8::MAX);
                            visible = true;
                        }
                        ui.label("Invoices");
                    });
                })
                .drop_without_applying_deltas();
            }
            assert!(visible);
        }
    }

    #[test]
    fn unavailable_primary_actions_keep_their_size_and_lose_the_accent() {
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = egui::Context::default();
            ctx.set_theme(mode);
            configure(&ctx);
            let colors = palette(&ctx);
            let render = |enabled: bool, parent: bool| {
                let mut commands = Vec::new();
                let frame = ctx.run_ui(egui::RawInput::default(), |ui| {
                    commands.clear();
                    if !parent {
                        ui.disable();
                    }
                    for button in [
                        primary(ui, "Scan").min_size(egui::vec2(180., CONTROL_HEIGHT)),
                        primary(ui, "Export"),
                        primary_cue(ui, "Keep edits", egui::Key::K),
                        primary(ui, "Apply"),
                    ] {
                        let command = ui.add_enabled(enabled, button);
                        assert_eq!(command.enabled(), enabled && parent);
                        commands.push(command.rect);
                    }
                });
                let expected = if enabled && parent {
                    colors.accent
                } else {
                    colors.surface
                };
                for bounds in &commands {
                    let fill = frame
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            egui::Shape::Rect(rect) if rect.rect == *bounds => Some(rect.fill),
                            _ => None,
                        })
                        .expect("visible button background");
                    let actual = fill.to_srgba_unmultiplied();
                    for (channel, component) in actual.iter().take(3).enumerate() {
                        // Converting back from premultiplied bytes costs at most two levels.
                        assert!(
                            component.abs_diff(expected[channel]) <= 2,
                            "{mode:?} {actual:?} {expected:?}"
                        );
                    }
                }
                frame.drop_without_applying_deltas();
                commands
            };
            let ready = render(true, true);
            assert_eq!(ready, render(false, true));
            assert_eq!(ready, render(true, false));
        }
    }

    #[test]
    fn inline_actions_meet_the_text_threshold_without_section_rules() {
        let ctx = egui::Context::default();
        configure(&ctx);
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(mode);
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let colors = palette(&ctx);
                assert!(!ui.visuals().indent_has_left_vline);
                assert!(!ui.spacing().indent_ends_with_horizontal_line);
                for surface in [colors.panel, colors.background, colors.surface] {
                    assert!(contrast(ui.visuals().hyperlink_color, surface) >= 4.5);
                }
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn enabled_text_meets_normal_size_contrast_in_both_appearances() {
        assert!(contrast(CLOSE_INK, CLOSE_HOVER) >= 4.5);
        for (palette, selection, hover) in [
            (DARK, SELECTED_DARK, HOVER_DARK),
            (LIGHT, SELECTED_LIGHT, HOVER_LIGHT),
        ] {
            for fill in [selection, hover] {
                assert!(contrast(palette.text, fill) >= 4.5);
                assert!(contrast(palette.muted, fill) >= 4.5);
            }
            for surface in [
                palette.panel,
                palette.title,
                palette.background,
                palette.surface,
            ] {
                assert!(contrast(palette.border, surface) >= 3.0);
                for ink in [
                    palette.text,
                    palette.muted,
                    palette.accent,
                    palette.error,
                    palette.success,
                ] {
                    let ratio = contrast(ink, surface);
                    assert!(
                        ratio >= 4.5,
                        "{ink:?} on {surface:?} has {ratio:.2} contrast"
                    );
                }
            }
            assert!(contrast(palette.accent_ink, palette.accent) >= 4.5);
        }
    }
}
