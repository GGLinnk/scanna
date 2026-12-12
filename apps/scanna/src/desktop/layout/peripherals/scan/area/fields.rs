use super::{
    AREA_ROOMY_HEIGHT, AreaDraft, Key, MAXIMUM_MM, MILLIMETER_STEP, Modifiers, ScanArea, egui,
    theme,
};

fn pair<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    fields: [(&str, &mut T); 2],
    minimum: f64,
    pixels: bool,
    mut edges: Option<&mut [bool; 2]>,
) -> bool {
    let (unit, step, maximum) = if pixels {
        (" px", 1., f64::from(i32::MAX))
    } else {
        (" mm", MILLIMETER_STEP, MAXIMUM_MM)
    };
    let mut changed = false;
    ui.columns(fields.len(), |columns| {
        for (index, (ui, (name, value))) in columns.iter_mut().zip(fields).enumerate() {
            let label = if let Some(enabled) = edges.as_deref_mut() {
                let (key, action, help, end) = if index == 0 {
                    (
                        Key::W,
                        "Maximum width",
                        "Extend to the right edge (Alt+W)",
                        "To right edge",
                    )
                } else {
                    (
                        Key::H,
                        "Maximum height",
                        "Extend to the bottom edge (Alt+H)",
                        "To bottom edge",
                    )
                };
                if ui.input_mut(|input| input.consume_key(Modifiers::ALT, key)) {
                    enabled[index] = !enabled[index];
                }
                let title = ui
                    .horizontal(|ui| {
                        let title = ui.label(theme::emphasis(name));
                        ui.add_space((super::SIZE_LABEL_WIDTH - title.rect.width()).max(0.));
                        ui.spacing_mut().icon_spacing = theme::ITEM_SPACE;
                        ui.checkbox(&mut enabled[index], "Max")
                            .accessible_name(action)
                            .on_hover_text(help);
                        title
                    })
                    .inner;
                if enabled[index] {
                    ui.add_sized(
                        [ui.available_width(), theme::FIELD_HEIGHT],
                        egui::Label::new(theme::muted(end)),
                    );
                    continue;
                }
                title
            } else {
                ui.label(theme::emphasis(name))
            };
            changed |= ui
                .add_sized(
                    [ui.available_width(), theme::FIELD_HEIGHT],
                    egui::DragValue::new(value)
                        .speed(step)
                        .range(minimum..=maximum)
                        .clamp_existing_to_range(false)
                        .suffix(unit),
                )
                .labelled_by(label.id)
                .changed();
        }
    });
    changed
}

// Keep unedited physical measurements when an integer pixel value is only an approximation.
fn preserve_dimensions(
    previous: ScanArea,
    mut converted: ScanArea,
    values: [u32; 4],
    dpi: [f32; 2],
) -> ScanArea {
    let Ok([left, top, width, height]) = previous.pixels(dpi) else {
        return converted;
    };
    let mut candidate = converted;
    if values[0] == left {
        candidate.left = previous.left;
    }
    if values[1] == top {
        candidate.top = previous.top;
    }
    if values[2] == width {
        candidate.width = previous.width;
    }
    if values[3] == height {
        candidate.height = previous.height;
    }
    // Rounding applies to both edges of an axis. Preserve only exact pixel matches.
    if let Ok([x, y, w, h]) = candidate.pixels(dpi) {
        if [x, w] == [values[0], values[2]] {
            converted.left = candidate.left;
            converted.width = candidate.width;
        }
        if [y, h] == [values[1], values[3]] {
            converted.top = candidate.top;
            converted.height = candidate.height;
        }
    }
    converted
}

impl AreaDraft {
    fn dimensions(&mut self, ui: &mut egui::Ui, mut area: ScanArea) {
        let initial = [
            area.width == ScanArea::TO_EDGE,
            area.height == ScanArea::TO_EDGE,
        ];
        let mut edges = initial;
        if initial[0] {
            area.width = self.fixed[0];
        }
        if initial[1] {
            area.height = self.fixed[1];
        }
        let dpi = self.request.resolution.map(|d| [d as f32; 2]);
        let bounds = self
            .invalid_pixels
            .or_else(|| dpi.and_then(|axes| area.pixels(axes).ok()));
        if bounds.is_none() {
            self.pixels = false;
        }
        let roomy = ui.available_height() >= AREA_ROOMY_HEIGHT;
        ui.horizontal(|ui| {
            ui.label(theme::emphasis("Dimensions").heading());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(bounds.is_some(), |ui| {
                    ui.selectable_value(&mut self.pixels, true, "px")
                        .on_disabled_hover_text(
                            "Pixel entry needs a known resolution and a representable area.",
                        );
                });
                if ui.selectable_value(&mut self.pixels, false, "mm").clicked() {
                    self.invalid_pixels = None;
                }
            });
        });
        ui.spacing_mut().item_spacing.x = super::AREA_GUTTER;
        if roomy {
            ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE + theme::ACTION_PADDING;
        }
        if self.pixels
            && let (Some(axes), Some([mut left, mut top, mut width, mut height])) = (dpi, bounds)
        {
            let resize = pair(
                ui,
                [("Width", &mut width), ("Height", &mut height)],
                1.,
                true,
                Some(&mut edges),
            );
            let moved = pair(
                ui,
                [("Left offset", &mut left), ("Top offset", &mut top)],
                0.,
                true,
                None,
            );
            if resize || moved {
                let values = [left, top, width, height];
                let Ok(converted) = ScanArea::from_pixels(values, axes) else {
                    self.invalid_pixels = Some(values);
                    return;
                };
                self.invalid_pixels = None;
                area = preserve_dimensions(area, converted, values, axes);
                self.custom |= resize;
            }
        } else {
            self.custom |= pair(
                ui,
                [("Width", &mut area.width), ("Height", &mut area.height)],
                MILLIMETER_STEP,
                false,
                Some(&mut edges),
            );
            pair(
                ui,
                [
                    ("Left offset", &mut area.left),
                    ("Top offset", &mut area.top),
                ],
                0.,
                false,
                None,
            );
        }
        ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE;
        if roomy {
            theme::separate_sections(ui);
        }
        if initial != edges {
            self.custom = edges.contains(&true)
                || matches!(area.paper_format(), super::PaperFormat::Custom { .. });
            self.invalid_pixels = None;
            if let Some((id, _)) = self.list_focus
                && ui.memory(|memory| memory.focused() == Some(id))
            {
                ui.memory_mut(|memory| memory.surrender_focus(id));
                self.list_focus = None;
            }
            ui.ctx().request_repaint();
        }
        self.fixed = [area.width, area.height];
        if edges[0] {
            area.width = ScanArea::TO_EDGE;
        }
        if edges[1] {
            area.height = ScanArea::TO_EDGE;
        }
        if area.uses_edge() {
            ui.label(theme::muted("Max starts at the selected offset."));
            self.request.area = Some(area);
            return;
        }
        let wide = area.width > area.height;
        let mut landscape = wide;
        ui.add_enabled_ui(
            area.width != area.height && self.invalid_pixels.is_none(),
            |ui| {
                if ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::L)) {
                    landscape = true;
                } else if ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::P)) {
                    landscape = false;
                }
                ui.spacing_mut().icon_spacing = theme::ITEM_SPACE;
                ui.columns(super::COMPACT_COLUMNS, |columns| {
                    columns[0]
                        .radio_value(&mut landscape, false, "Portrait")
                        .on_hover_text("Alt+P");
                    columns[1]
                        .radio_value(&mut landscape, true, "Landscape")
                        .on_hover_text("Alt+L");
                });
            },
        );
        if wide != landscape {
            area = area.transposed();
            self.fixed = [area.width, area.height];
        }
        self.request.area = Some(area);
    }

    pub(super) fn fields(&mut self, ui: &mut egui::Ui, active: bool, same: bool) -> bool {
        if let Some(area) = self.request.area {
            self.dimensions(ui, area);
        } else {
            ui.label(theme::emphasis("Entire source").heading());
            theme::separate_sections(ui);
            ui.label("Scan the entire source at the selected resolution.");
            theme::separate_sections(ui);
            ui.label(theme::muted(
                "Choose a size to limit the scan. Offsets start at the top left.",
            ));
            theme::separate_sections(ui);
            ui.label(theme::muted(
                "The paper size and page crops stay unchanged.",
            ));
        }
        theme::separate_sections(ui);
        let warning = if !active {
            Some("Finish the current operation before applying changes.")
        } else if !same {
            Some("The source or settings changed. Reopen Scan area.")
        } else if self.invalid_pixels.is_some() {
            Some("Use smaller pixel coordinates or return to millimeters.")
        } else {
            match self.request.area_pixels() {
                Err(_) => Some("This area does not fit. Change its size, orientation or offsets."),
                Ok(Some([_, _, width, height])) => {
                    let dpi = self.request.resolution.expect("Pixel bounds require DPI");
                    ui.label(theme::muted(format!("{width} × {height} px at {dpi} DPI")));
                    None
                }
                Ok(None) => {
                    if self.request.area.is_some_and(ScanArea::uses_edge) {
                        ui.label(theme::muted("The source sets the final size."));
                    }
                    None
                }
            }
        };
        if let Some(message) = warning {
            ui.colored_label(theme::palette(ui.ctx()).error, message);
        }
        warning.is_none()
    }
}
