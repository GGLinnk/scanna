use crate::desktop::theme;
use eframe::egui::{self, Color32, ComboBox, DragValue, Sense, Stroke, Ui};
use scanna::{Cleanup, Film, Levels, Reduction};

pub(super) fn controls(ui: &mut Ui, cleanup: &mut Cleanup) {
    if cleanup.sharpen {
        let mut sharpness = cleanup.sharpness.unwrap_or(1);
        ui.label(theme::muted("Sharpening strength"));
        if ui.add(egui::Slider::new(&mut sharpness, 1..=5)).changed() {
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
    ui.collapsing("Levels and color", |ui| {
        let levels = &mut cleanup.levels;
        ui.checkbox(&mut levels.automatic, "Auto levels");
        ui.horizontal_wrapped(|ui| {
            ui.label("Black");
            ui.add(DragValue::new(&mut levels.black).range(0..=levels.white.saturating_sub(1)));
            ui.label("White");
            ui.add(DragValue::new(&mut levels.white).range(levels.black.saturating_add(1)..=255));
        });
        ui.horizontal(|ui| {
            ui.label("Gamma");
            let mut value = f32::from(levels.gamma) / 100.;
            if ui
                .add(DragValue::new(&mut value).range(0.01..=10.).speed(0.01))
                .changed()
            {
                levels.gamma = (value * 100.).round() as u16;
            }
        });
        for (label, setting, range) in [
            ("Hue", &mut levels.hue, -180..=180),
            ("Saturation", &mut levels.saturation, -100..=100),
        ] {
            ui.label(theme::muted(label));
            ui.add(egui::Slider::new(setting, range));
        }
        for (channel, label) in levels.channels.iter_mut().zip(["Red", "Green", "Blue"]) {
            ui.label(theme::muted(label));
            ui.add(egui::Slider::new(channel, -255..=255));
        }
        ui.label("Tone curve");
        curve(ui, levels);
    });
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
            ui.label("Fine rotation");
            let mut angle = f32::from(cleanup.angle_tenths) / 10.;
            if ui
                .add(
                    DragValue::new(&mut angle)
                        .range(-45.0..=45.0)
                        .speed(0.1)
                        .suffix("°"),
                )
                .changed()
            {
                cleanup.angle_tenths = (angle * 10.).round() as i16;
            }
        });
    });
}

fn curve(ui: &mut Ui, levels: &mut Levels) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 106.),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4., theme::palette(ui.ctx()).background);
    let at = |[x, y]: [u8; 2]| {
        egui::pos2(
            rect.left() + rect.width() * f32::from(x) / 255.,
            rect.bottom() - rect.height() * f32::from(y) / 255.,
        )
    };
    for s in [64, 128, 192] {
        painter.line_segment(
            [at([s, 0]), at([s, 255])],
            Stroke::new(1., theme::palette(ui.ctx()).border),
        );
        painter.line_segment(
            [at([0, s]), at([255, s])],
            Stroke::new(1., theme::palette(ui.ctx()).border),
        );
    }
    let points = &mut levels.curve;
    let mut previous = at([0, 0]);
    for &point in points.iter().chain(std::iter::once(&[255, 255])) {
        painter.line_segment(
            [previous, at(point)],
            Stroke::new(1.7, theme::palette(ui.ctx()).accent),
        );
        previous = at(point);
    }
    for &point in points.iter() {
        painter.circle_filled(at(point), 4., Color32::WHITE);
    }
    if let Some(pos) = response.interact_pointer_pos() {
        let x = (255. * (pos.x - rect.left()) / rect.width()).round() as u8;
        let y = (255. * (rect.bottom() - pos.y) / rect.height()).round() as u8;
        let nearest = points.iter().position(|p| at(*p).distance(pos) < 9.);
        if response.secondary_clicked() {
            if let Some(index) = nearest {
                points.remove(index);
            }
        } else if response.clicked() || response.drag_started() {
            let index = nearest.unwrap_or_else(|| {
                let index = points.partition_point(|p| p[0] < x);
                if points.get(index).is_none_or(|p| p[0] != x) {
                    points.insert(index, [x, y]);
                }
                index
            });
            ui.data_mut(|d| d.insert_temp(response.id, index));
        }
        if response.dragged()
            && let Some(i) = ui.data(|d| d.get_temp::<usize>(response.id))
            && i < points.len()
        {
            let min = if i > 0 {
                points[i - 1][0].saturating_add(1)
            } else {
                0
            };
            let max = points.get(i + 1).map_or(255, |p| p[0].saturating_sub(1));
            points[i] = [x.clamp(min, max), y];
        }
    }
    response.on_hover_text("Click to add a point, drag to move it or right-click to remove it.");
    let mut remove = None;
    for index in 0..points.len() {
        let min = if index > 0 {
            points[index - 1][0].saturating_add(1)
        } else {
            0
        };
        let max = points
            .get(index + 1)
            .map_or(255, |p| p[0].saturating_sub(1));
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut points[index][0])
                    .range(min..=max)
                    .prefix("In "),
            );
            ui.add(DragValue::new(&mut points[index][1]).prefix("Out "));
            if ui.small_button("−").on_hover_text("Remove point").clicked() {
                remove = Some(index);
            }
        });
    }
    if let Some(index) = remove {
        points.remove(index);
    }
    if ui.link("Reset curve").clicked() {
        points.clear();
    }
}
