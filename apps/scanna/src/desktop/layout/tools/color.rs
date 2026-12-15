use crate::desktop::theme;
mod curve;
mod defaults;
use defaults::*;
use eframe::egui::{self, ComboBox, DragValue, Ui};
use scanna::{Cleanup, Film, Levels, Reduction};

pub(super) fn slider(ui: &mut Ui, label: &str, value: &mut i16, bound: i16, suffix: &str) {
    let caption = ui.label(theme::muted(label));
    ui.horizontal(|ui| {
        let reserve = NUMBER_WIDTH + ui.spacing().item_spacing.x;
        ui.spacing_mut().slider_width = (ui.available_width() - reserve).max(1.);
        let range = -bound..=bound;
        theme::slider(
            ui,
            egui::Slider::new(value, range.clone()).show_value(false),
        )
        .labelled_by(caption.id)
        .on_hover_text(format!("{}{} to {bound}{suffix}", -bound, suffix));
        ui.add_sized(
            [NUMBER_WIDTH, theme::FIELD_HEIGHT],
            DragValue::new(value).range(range).suffix(suffix),
        )
        .labelled_by(caption.id);
    });
}

fn levels(ui: &mut Ui, levels: &mut Levels, focus: bool) {
    ui.checkbox(&mut levels.automatic, "Auto levels");
    egui::Grid::new("level-inputs")
        .num_columns(2)
        .show(ui, |ui| {
            let black = ui.label("Black point");
            ui.add_sized(
                [NUMBER_WIDTH, theme::FIELD_HEIGHT],
                DragValue::new(&mut levels.black).range(0..=levels.white.saturating_sub(1)),
            )
            .labelled_by(black.id);
            ui.end_row();
            let white = ui.label("White point");
            ui.add_sized(
                [NUMBER_WIDTH, theme::FIELD_HEIGHT],
                DragValue::new(&mut levels.white).range(levels.black.saturating_add(1)..=u8::MAX),
            )
            .labelled_by(white.id);
            ui.end_row();
            let gamma = ui.label("Gamma");
            let mut value = f32::from(levels.gamma) / GAMMA_SCALE;
            if ui
                .add_sized(
                    [NUMBER_WIDTH, theme::FIELD_HEIGHT],
                    DragValue::new(&mut value)
                        .range(GAMMA_RANGE)
                        .speed(GAMMA_STEP),
                )
                .labelled_by(gamma.id)
                .changed()
            {
                levels.gamma = (value * GAMMA_SCALE).round() as u16;
            }
            ui.end_row();
        });
    slider(ui, "Hue", &mut levels.hue, HUE_LIMIT, "°");
    slider(
        ui,
        "Saturation",
        &mut levels.saturation,
        SATURATION_LIMIT,
        "%",
    );
    for (channel, label) in levels.channels.iter_mut().zip(["Red", "Green", "Blue"]) {
        slider(ui, label, channel, i16::from(u8::MAX), "");
    }
    curve::show(ui, &mut levels.curve, focus);
}

pub(super) fn controls(ui: &mut Ui, cleanup: &mut Cleanup, focus_curve: &mut bool) {
    if cleanup.sharpen {
        let mut sharpness = cleanup.sharpness.unwrap_or(1);
        let caption = ui.label(theme::muted("Sharpening strength"));
        ui.spacing_mut().slider_width = ui.available_width() - NUMBER_WIDTH;
        if theme::slider(ui, egui::Slider::new(&mut sharpness, 1..=5))
            .labelled_by(caption.id)
            .changed()
        {
            cleanup.sharpness = Some(sharpness);
        }
    } else {
        cleanup.sharpness = None;
    }
    ui.collapsing("Crop and output size", |ui| {
        let mut cropped = cleanup.pixel_crop.is_some();
        if ui.checkbox(&mut cropped, "Crop each page").changed() {
            cleanup.pixel_crop = cropped.then_some([0, 0, 100, 100]);
        }
        if let Some(bounds) = &mut cleanup.pixel_crop {
            for (index, label) in ["Left", "Top", "Width", "Height"].into_iter().enumerate() {
                ui.horizontal(|ui| {
                    let caption = ui.label(label);
                    ui.add(
                        DragValue::new(&mut bounds[index])
                            .range(u32::from(index >= 2)..=u32::MAX)
                            .suffix(" px"),
                    )
                    .labelled_by(caption.id);
                });
            }
        }
        ui.label(theme::muted("Fit without stretching"));
        for (name, setting, default) in [
            ("Width", &mut cleanup.resize.width, 1600),
            ("Height", &mut cleanup.resize.height, 1200),
        ] {
            ui.horizontal(|ui| {
                let mut enabled = setting.is_some();
                let label = ui.checkbox(&mut enabled, name);
                if label.changed() {
                    *setting = enabled.then_some(default);
                }
                if let Some(value) = setting {
                    ui.add(
                        DragValue::new(value)
                            .range(1..=scanna::Resize::MAX_EDGE)
                            .suffix(" px"),
                    )
                    .labelled_by(label.id);
                }
            });
        }
    });
    let section = egui::CollapsingHeader::new("Levels and color")
        .open(focus_curve.then_some(true))
        .show(ui, |ui| levels(ui, &mut cleanup.levels, *focus_curve));
    if section.fully_open() {
        *focus_curve = false;
    } else if *focus_curve {
        // Keyboard focus must land on a visible action even at a high frame rate.
        ui.ctx()
            .animate_bool_with_time(section.header_response.id, true, 0.);
        ui.request_repaint();
    }
    ui.collapsing("Film and restoration", |ui| {
        let film = &mut cleanup.film;
        let choices = [
            (Film::Off, "No film correction"),
            (Film::ColorNegative, "Color negative"),
            (Film::MonoNegative, "B&W negative"),
            (Film::Slide, "Slide"),
        ];
        let current = choices
            .iter()
            .find(|(f, _)| f == film)
            .map_or("", |(_, label)| *label);
        ComboBox::from_id_salt("film")
            .width(ui.available_width())
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (f, name) in choices {
                    ui.selectable_value(film, f, name);
                }
            });
        for (title, value) in [("Grain", &mut cleanup.grain), ("Dust", &mut cleanup.dust)] {
            ComboBox::from_label(title)
                .selected_text(format!("{value:?}"))
                .show_ui(ui, |ui| {
                    for option in [
                        Reduction::Off,
                        Reduction::Light,
                        Reduction::Medium,
                        Reduction::Heavy,
                    ] {
                        ui.selectable_value(value, option, format!("{option:?}"));
                    }
                });
        }
        let mut enabled = cleanup.descreen_dpi.is_some();
        if ui.checkbox(&mut enabled, "Descreen print").changed() {
            cleanup.descreen_dpi = enabled.then_some(150);
        }
        if let Some(value) = cleanup.descreen_dpi.as_mut() {
            ui.add(DragValue::new(value).range(25..=300).suffix(" lpi"));
        }
        ui.horizontal(|ui| {
            let label = ui.label("Fine rotation");
            let mut angle = f32::from(cleanup.angle_tenths) / 10.;
            if ui
                .add(
                    DragValue::new(&mut angle)
                        .range(-45.0..=45.0)
                        .speed(0.1)
                        .suffix("°"),
                )
                .labelled_by(label.id)
                .changed()
            {
                cleanup.angle_tenths = (angle * 10.).round() as i16;
            }
        });
    });
}
