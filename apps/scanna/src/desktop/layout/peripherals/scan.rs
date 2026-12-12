mod defaults;
mod next_group;
pub(super) use next_group::show as group_window;
mod series;
use crate::desktop::theme::Icon;
use defaults::*;

use eframe::egui::{self, RichText};

use crate::{
    desktop::{
        Workspace,
        layout::{FEEDER_HEADING_MIN_WINDOW_HEIGHT, ROOMY_HEIGHT, chrome},
        theme,
    },
    scanner::{self, Control, Values, color_label},
};

pub(in crate::desktop::layout) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let active = !workspace.scanner_busy() && scanner::AVAILABLE;
    let settings_enabled = active && workspace.scanner.series_pages().is_none();
    let panel = egui::Panel::bottom("scan-actions").frame(egui::Frame::NONE);
    super::super::bottom_panel(ui, panel, |ui| actions(workspace, ui, active));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SECTION_SPACE * 2.;
        if theme::tab(ui, !workspace.edits.adjusting, "Capture").clicked() {
            workspace.edits.adjusting = false;
            workspace.edits.focus_curve = false;
        }
        if theme::tab(ui, workspace.edits.adjusting, "Adjust").clicked() {
            workspace.edits.adjusting = true;
        }
    });
    theme::separate_sections(ui);
    egui::ScrollArea::vertical()
        .id_salt("scanner-settings")
        .animated(!workspace.edits.focus_curve)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if workspace.edits.adjusting {
                super::super::tools::adjustments(workspace, ui);
                return;
            }
            if let Some(session) = workspace.series() {
                if series::summary(workspace, ui, session) {
                    workspace.open_next_group(ui.ctx());
                }
                return;
            }
            let tall = ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT;
            ui.spacing_mut().item_spacing = egui::vec2(
                theme::SECTION_SPACE + theme::ACTION_PADDING,
                theme::ACTION_PADDING,
            );
            ui.add_enabled_ui(settings_enabled, |ui| device(workspace, ui));
            if let Some(worker) = &workspace.scanner_worker {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(BUSY_INDICATOR));
                    ui.label(theme::muted(worker.label()));
                });
            } else if !scanner::AVAILABLE {
                ui.label(theme::muted(
                    "Direct scanning is unavailable on this platform.",
                ));
            } else if !workspace.scanner.status.text.is_empty() {
                let status = &workspace.scanner.status;
                let message = if status.details.is_empty() {
                    theme::muted(&status.text)
                } else {
                    RichText::new(&status.text).color(theme::palette(ui.ctx()).error)
                };
                ui.label(message);
                if !status.details.is_empty() {
                    egui::CollapsingHeader::new("Scanner details").show(ui, |ui| {
                        for detail in &status.details {
                            ui.add(egui::Label::new(detail).selectable(true).wrap());
                        }
                    });
                }
            }
            if settings_enabled
                && workspace.scanner.devices.is_empty()
                && ui.link("Try a sample scan").clicked()
            {
                workspace.choose_sample(ui.ctx());
            }
            ui.add_enabled_ui(settings_enabled, |ui| {
                if tall {
                    ui.add_space(theme::SECTION_SPACE + theme::ACTION_PADDING);
                } else if !workspace.scanner.can_edit_duplex() {
                    ui.add_space(theme::ITEM_SPACE);
                }
                settings(workspace, ui);
                ui.add_space(if tall {
                    theme::SECTION_SPACE * 2.
                } else {
                    theme::SECTION_SPACE
                });
                profile_controls(workspace, ui);
            });
        });
}

fn profile_controls(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let scanner = &mut workspace.scanner;
    let group_editor = |ui: &mut egui::Ui, name: &mut String| {
        let group = ui.label(theme::emphasis("Group"));
        ui.add(
            theme::field(name)
                .hint_text("Optional")
                .desired_width(f32::INFINITY),
        )
        .labelled_by(group.id);
    };
    if scanner.can_start_series() {
        let tall = ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT;
        if tall {
            group_editor(ui, &mut scanner.options.group);
            theme::separate_groups(ui);
            ui.label(theme::emphasis("Series settings").heading());
            ui.add_space(theme::SECTION_SPACE);
        }
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - 2. * gap - SERIES_TIME_WIDTH - CAPTURE_LIMIT_WIDTH)
            .max(MINIMUM_GROUP_WIDTH);
        ui.horizontal_top(|ui| {
            if !tall {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    group_editor(ui, &mut scanner.options.group);
                });
            }
            let column_width = (ui.available_width() - gap) / 2.;
            ui.vertical(|ui| {
                let width = if tall { column_width } else { SERIES_TIME_WIDTH };
                ui.set_width(width);
                let label = ui.label(theme::emphasis("Delay"));
                ui.add_sized(
                    [width, theme::FIELD_HEIGHT],
                    egui::DragValue::new(&mut scanner.options.interval_seconds).custom_formatter(
                        |seconds, _| {
                            if seconds == 0. {
                                "Manual".to_owned()
                            } else {
                                format!("{seconds:.0} s")
                            }
                        },
                    ),
                )
                .labelled_by(label.id)
                .on_hover_text(
                    "Zero waits for Enter. A positive delay starts the next scan automatically.",
                );
            });
            ui.vertical(|ui| {
                let width = if tall { column_width } else { CAPTURE_LIMIT_WIDTH };
                ui.set_width(width);
                let label = ui.label(theme::emphasis("Scans"));
                ui.add_sized(
                    [width, theme::FIELD_HEIGHT],
                    egui::DragValue::new(&mut scanner.capture_limit)
                        .custom_formatter(|n, _| count_label(n, "Any")),
                )
                .labelled_by(label.id)
                .on_hover_text(
                    "Set the number of flatbed scans in a series. Zero continues until you finish. One scan can produce several pages.",
                );
            });
        });
        return;
    }
    if !scanner.can_repeat_feeder() {
        group_editor(ui, &mut scanner.options.group);
        return;
    }
    if ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT {
        group_editor(ui, &mut scanner.options.group);
        theme::separate_groups(ui);
        if ui.ctx().viewport_rect().height() >= FEEDER_HEADING_MIN_WINDOW_HEIGHT {
            ui.label(theme::emphasis("Feeder settings").heading());
            ui.add_space(theme::SECTION_SPACE);
        }
    }
    feeder_controls(workspace, ui);
}

fn feeder_controls(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let scanner = &mut workspace.scanner;
    let sides = if scanner.sources[scanner.source].duplex {
        DUPLEX_FACES
    } else {
        1
    };
    let mut sheets = scanner.page_limit / sides;
    // A zero interval means manual on glass, but the feeder always waits at least one second.
    let mut delay = scanner.options.interval_seconds.max(1);
    let batches = &mut scanner.options.batch.feeder_limit;
    let width = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / FEEDER_COLUMNS as f32;
    let stacked = [
        sheets.to_string(),
        batches.to_string(),
        format!("{delay} s"),
    ]
    .iter()
    .any(|value| theme::button_width(ui, value) > width);
    let fields = [
        (
            "Sheets",
            egui::DragValue::new(&mut sheets)
                .range(0..=i32::MAX as u32 / sides)
                .custom_formatter(|n, _| count_label(n, "All")),
            "Sheets per batch. Zero scans the whole stack, including blank sheets.",
        ),
        (
            "Batches",
            egui::DragValue::new(batches)
                .range(0..=MAX_BATCH_COUNT)
                .clamp_existing_to_range(false)
                .custom_formatter(|n, _| count_label(n, "Any")),
            "Number of batches to repeat. Zero continues until you finish.",
        ),
        (
            "Delay",
            egui::DragValue::new(&mut delay)
                .range(1..=u32::MAX)
                .suffix(" s"),
            "Seconds between feeder requests. The minimum is one second.",
        ),
    ];
    let mut changed = [false; FEEDER_COLUMNS];
    let count = if stacked { 1 } else { fields.len() };
    ui.columns(count, |columns| {
        for (index, (name, field, hint)) in fields.into_iter().enumerate() {
            let ui = &mut columns[index % count];
            let label = ui.label(theme::emphasis(name));
            changed[index] = ui
                .add_sized([ui.available_width(), theme::FIELD_HEIGHT], field)
                .labelled_by(label.id)
                .on_hover_text(hint)
                .changed();
        }
    });
    let [sheet_change, _, delay_change] = changed;
    if sheet_change {
        scanner.page_limit = sheets * sides;
    }
    if delay_change {
        scanner.options.interval_seconds = delay;
    }
}

fn count_label(value: f64, empty: &str) -> String {
    if value == 0. {
        empty.to_owned()
    } else {
        format!("{value:.0}")
    }
}

fn device(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let mut refresh = false;
    let label = ui
        .horizontal(|ui| {
            let label = ui.label(theme::emphasis("Scanner").heading());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                refresh = ui
                    .add(theme::quiet("Refresh"))
                    .on_hover_text("Find connected scanners")
                    .clicked();
            });
            label
        })
        .inner;
    if refresh {
        workspace.refresh_scanners(ui.ctx());
    }
    let mut selected = workspace.scanner.device;
    ui.add_enabled_ui(!workspace.scanner.devices.is_empty(), |ui| {
        let device = workspace.scanner.devices.get(selected);
        let name = device.map_or("No scanner selected", |device| device.label.as_str());
        egui::ComboBox::from_id_salt("scanner-device")
            .width(ui.available_width())
            .selected_text(name)
            .truncate()
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for (index, scanner) in workspace.scanner.devices.iter().enumerate() {
                    ui.selectable_value(&mut selected, index, &scanner.label);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(name);
    });
    if selected != workspace.scanner.device {
        workspace.choose_scanner(selected, ui.ctx());
    }
}

fn source_label(workspace: &mut Workspace, ui: &mut egui::Ui) -> egui::Response {
    if !workspace.scanner.can_edit_duplex() {
        return ui.label(theme::emphasis("Source"));
    }
    let height = if ui.ctx().viewport_rect().height() < ROOMY_HEIGHT {
        COMPACT_SOURCE_HEIGHT
    } else {
        theme::FIELD_HEIGHT
    };
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().interact_size.y = height;
            let label = ui.label(theme::emphasis("Source"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if workspace.scanner.options.cleanup.skip_blank {
                    ui.label(theme::muted("All blanks skipped"))
                        .on_hover_text(super::super::ALL_BLANKS_HINT);
                } else {
                    let mut skip = workspace.skips_blank_backs();
                    if ui
                        .checkbox(&mut skip, "Skip blank backs")
                        .on_hover_text(super::super::SKIP_BACKS_HINT)
                        .changed()
                    {
                        workspace.set_skip_blank_backs(skip);
                    }
                }
            });
            label
        },
    )
    .inner
}

fn settings(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let label = source_label(workspace, ui);
    let mut selected = workspace.scanner.source;
    let source = workspace.scanner.sources.get(selected);
    ui.add_enabled_ui(source.is_some(), |ui| {
        let name = source.map_or("No source selected", |source| source.label.as_str());
        egui::ComboBox::from_id_salt("scanner-source")
            .width(ui.available_width())
            .selected_text(name)
            .truncate()
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for (index, source) in workspace.scanner.sources.iter().enumerate() {
                    ui.selectable_value(&mut selected, index, &source.label);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(name);
    });
    if selected != workspace.scanner.source {
        workspace.select_source(selected);
    }

    let source = workspace.scanner.sources.get(selected);
    let [resolution, color, brightness, contrast] = &mut workspace.scanner.settings;
    let mut resolution_field = |ui: &mut egui::Ui| {
        number(
            ui,
            "Resolution",
            source.and_then(|s| s.resolution.as_ref()),
            resolution,
            |value| format!("{value} DPI"),
        )
    };
    let mut color_field = |ui: &mut egui::Ui| {
        number(
            ui,
            "Color mode",
            source.and_then(|s| s.color.as_ref()),
            color,
            |value| color_label(value).to_owned(),
        )
    };
    let tall = ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT;
    ui.add_space(if tall {
        theme::SECTION_SPACE + theme::ACTION_PADDING
    } else {
        theme::ITEM_SPACE
    });
    let compact = source.is_some_and(|s| {
        [&s.resolution, &s.color].into_iter().all(|control| {
            matches!(
                control,
                Some(Control {
                    values: Values::List(_),
                    ..
                })
            )
        })
    });
    let mut changed = if compact {
        ui.columns(COMPACT_COLUMNS, |columns| {
            resolution_field(&mut columns[0]) | color_field(&mut columns[1])
        })
    } else {
        let resolution_changed = resolution_field(ui);
        theme::separate_sections(ui);
        resolution_changed | color_field(ui)
    };
    if let Some(source) = source {
        for (title, control, setting) in [
            ("Brightness", source.brightness.as_ref(), brightness),
            ("Contrast", source.contrast.as_ref(), contrast),
        ] {
            if control.is_some() {
                changed |= number(ui, title, control, setting, |value| value.to_string());
            }
        }
    }
    if source.is_some() {
        if tall {
            theme::separate_sections(ui);
        }
        let before = workspace.scanner.area;
        let mut enabled = before.is_some();
        let mut limit = |ui: &mut egui::Ui, label| {
            ui.checkbox(&mut enabled, label).on_hover_text(
                "Set a physical rectangle before scanning. Page crops are relative to this rectangle."
            ).changed()
        };
        let area_changed = if workspace.scanner.can_edit_duplex() {
            ui.columns(COMPACT_COLUMNS, |columns| {
                let area_changed = limit(&mut columns[0], "Limit area");
                let mut turn = workspace.duplex_back() == scanna::DuplexBack::Rotate180;
                if columns[1]
                    .checkbox(&mut turn, "Turn backs")
                    .on_hover_text(super::super::BACK_SIDE_HINT)
                    .changed()
                {
                    workspace.scanner.toggle_backs();
                }
                area_changed
            })
        } else {
            limit(ui, "Limit scan area")
        };
        if area_changed {
            workspace.scanner.area = enabled.then_some(scanna::ScanArea {
                left: 0.,
                top: 0.,
                width: 100.,
                height: 75.,
            });
        }
        if let Some(area) = &mut workspace.scanner.area {
            egui::Grid::new("source-rectangle")
                .num_columns(2)
                .show(ui, |ui| {
                    for (title, value, minimum) in [
                        ("Left", &mut area.left, 0.),
                        ("Top", &mut area.top, 0.),
                        ("Width", &mut area.width, 0.1),
                        ("Height", &mut area.height, 0.1),
                    ] {
                        let label = ui.label(title);
                        ui.add(
                            egui::DragValue::new(value)
                                .suffix(" mm")
                                .speed(0.1)
                                .range(minimum..=10000.),
                        )
                        .labelled_by(label.id);
                        ui.end_row();
                    }
                });
        }
        changed |= before != workspace.scanner.area;
    }
    if changed {
        workspace.scan_settings_changed();
    }
}

fn number(
    ui: &mut egui::Ui,
    title: &str,
    control: Option<&Control>,
    setting: &mut Option<i32>,
    label: impl Fn(i32) -> String,
) -> bool {
    let title_label = ui.label(theme::emphasis(title));
    let (Some(control), Some(value)) = (control, setting) else {
        ui.add_enabled_ui(false, |ui| {
            egui::ComboBox::from_id_salt(title)
                .width(ui.available_width())
                .selected_text("Device default")
                .show_ui(ui, |_| {})
                .response
                .labelled_by(title_label.id);
        });
        return false;
    };
    let previous = *value;
    match &control.values {
        Values::List(values) => {
            let full = label(*value);
            let short = if ui.available_width() < FULL_CONTROL_WIDTH {
                match full.as_str() {
                    "Black and white" => "B&W",
                    "Dithered black and white" => "Dithered",
                    "Threshold color" => "Threshold",
                    "Dithered color" => "Dithered",
                    "Driver-specific color" => "Custom",
                    value => value
                        .strip_prefix("Color (")
                        .and_then(|mode| mode.strip_suffix(')'))
                        .unwrap_or(value),
                }
            } else {
                &full
            };
            egui::ComboBox::from_id_salt(title)
                .width(ui.available_width())
                .selected_text(short)
                .truncate()
                .show_ui(ui, |ui| {
                    theme::menu_list(ui);
                    for &item in values {
                        ui.selectable_value(value, item, label(item));
                    }
                })
                .response
                .labelled_by(title_label.id)
                .on_hover_text(full);
        }
        &Values::Range { min, max, step } => {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(64.0);
                ui.add(
                    egui::Slider::new(value, min..=max)
                        .step_by(f64::from(step.max(1)))
                        .custom_formatter(|number, _| label(number as i32)),
                )
                .labelled_by(title_label.id);
            });
            *value = control.values.nearest(*value);
        }
    }
    *value != previous
}

fn scan_button(
    ui: &mut egui::Ui,
    name: &'static str,
    enabled: bool,
    button: egui::Button<'_>,
) -> egui::Response {
    ui.vertical_centered(|ui| {
        ui.push_id(name, |ui| {
            let id = ui.next_auto_id();
            if ui.memory(|memory| memory.has_focus(id)) {
                // egui activates a focused button on key repeats as well as the first press.
                ui.input_mut(|input| {
                    input.events.retain(|event| {
                        !matches!(
                            event,
                            egui::Event::Key {
                                key: egui::Key::Enter | egui::Key::Space,
                                pressed: true,
                                repeat: true,
                                ..
                            }
                        )
                    })
                });
            }
            ui.add_enabled(enabled, button)
        })
        .inner
    })
    .inner
}

fn series_controls(ui: &mut egui::Ui, active: bool) -> (egui::Response, egui::Response) {
    let size = egui::vec2(ui.available_width(), theme::CONTROL_HEIGHT);
    let next = scan_button(
        ui,
        "next-series-page",
        active,
        theme::primary(ui, "Scan now").min_size(size),
    );
    let finish = scan_button(
        ui,
        "finish-series",
        active,
        theme::button("Finish series").min_size(size),
    );
    (next, finish)
}

fn profiles(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let name = workspace
        .preferences
        .store
        .active
        .as_deref()
        .unwrap_or("Profiles");
    let profiles = theme::tool(Icon::Adjust, name).truncate();
    if ui
        .add_enabled(active, profiles)
        .on_hover_text(format!(
            "Profiles and devices ({})",
            chrome::shortcut(egui::Key::Comma)
        ))
        .clicked()
    {
        workspace.preferences.visible = true;
    }
}

fn actions(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    theme::separate_sections(ui);
    if let Some(transfer) = &workspace.scanner.transfer {
        let canceling = transfer.cancellation_requested();
        let label = if canceling {
            "Canceling…"
        } else {
            "Cancel scan"
        };
        let cancel =
            theme::button(label).min_size(egui::vec2(ui.available_width(), theme::CONTROL_HEIGHT));
        if scan_button(ui, "cancel-scan", !canceling, cancel).clicked() {
            workspace.cancel_scan();
        }
        return;
    }
    if workspace.series().is_some() {
        series::progress(workspace, ui, active);
        let (next, finish) = series_controls(ui, active);
        if next.clicked() {
            workspace.run_scan(false, ui.ctx());
        } else if finish.clicked() {
            workspace.end_series(ui.ctx());
        }
        return;
    }
    // Allow two equal actions to fit even when the sidebar is dragged to its minimum.
    ui.spacing_mut().button_padding.x = ui.spacing().button_padding.y;
    let feeder = workspace.scanner.can_repeat_feeder();
    if feeder {
        theme::action_row(ui, |ui| {
            if ui.ctx().viewport_rect().height() < ROOMY_HEIGHT {
                let label = ui.label(theme::emphasis("Group"));
                let width = ui.available_width() - PROFILE_WIDTH - theme::SECTION_SPACE * 2.;
                ui.add_enabled_ui(active, |ui| {
                    ui.add_sized(
                        [width, theme::FIELD_HEIGHT],
                        theme::field(&mut workspace.scanner.options.group)
                            .id_salt("feeder-group")
                            .hint_text("Optional"),
                    )
                    .labelled_by(label.id);
                });
            } else {
                let source = &workspace.scanner.sources[workspace.scanner.source];
                ui.label(theme::muted(if source.duplex {
                    "2 sides per sheet"
                } else {
                    "1 side per sheet"
                }));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_max_width(PROFILE_WIDTH);
                profiles(workspace, ui, active);
            });
        });
    } else {
        ui.columns(COMPACT_COLUMNS, |columns| {
            columns[0].vertical_centered(|ui| profiles(workspace, ui, active));
            let source = workspace.scanner.sources.get(workspace.scanner.source);
            let preview = if columns[1].available_width() >= FULL_CONTROL_WIDTH {
                theme::tool(Icon::Preview, "Preview scan")
            } else {
                theme::quiet("Preview scan")
            };
            if scan_button(
                &mut columns[1],
                "scan-preview",
                active && source.is_some_and(|source| !source.feeder),
                preview,
            )
            .on_hover_text("Acquire an overview of the scanner bed")
            .on_disabled_hover_text("Preview requires a flatbed source.")
            .clicked()
            {
                workspace.run_scan(true, columns[1].ctx());
            }
        });
    }
    let scan_action = theme::primary(ui, "Scan");
    ui.columns(COMPACT_COLUMNS, |columns| {
        let width = columns[0].available_width();
        let size = egui::vec2(width, theme::CONTROL_HEIGHT);
        if scan_button(
            &mut columns[0],
            "scan-one-page",
            active && !workspace.scanner.sources.is_empty(),
            scan_action.min_size(size),
        )
        .on_hover_text(chrome::shortcut(egui::Key::N))
        .on_disabled_hover_text("Select a connected scanner and source to scan.")
        .clicked()
        {
            workspace.run_scan(false, columns[0].ctx());
        }
        let label = if feeder { "Repeat" } else { "Scan series" };
        let series = if width >= FULL_CONTROL_WIDTH {
            egui::Button::new((Icon::Stack.atom(), label))
        } else {
            egui::Button::new(label)
        };
        if scan_button(
            &mut columns[1],
            "start-series",
            active && (feeder || workspace.scanner.can_start_series()),
            series.min_size(size),
        )
        .on_hover_text(if feeder {
            "Repeat feeder batches, waiting for paper when empty"
        } else {
            "Scan flatbed pages one at a time with the same settings"
        })
        .on_disabled_hover_text("Select a scanner and a source first.")
        .clicked()
        {
            workspace.start_series(columns[1].ctx());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, RawInput};

    #[derive(Copy, Clone)]
    enum Focus {
        Next,
        Finish,
        Editor,
    }

    fn key(pressed: bool, repeat: bool) -> Event {
        Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed,
            repeat,
            modifiers: Modifiers::NONE,
        }
    }

    fn frame(ctx: &Context, focus: Option<Focus>, events: Vec<Event>) -> [bool; 3] {
        let input = RawInput {
            events,
            ..RawInput::default()
        };
        let mut activated = [false; 3];
        let mut text = String::new();
        let mut output = ctx.run_ui(input, |ui| {
            activated[0] |= Workspace::take_series_enter(ui.ctx());
            let (next, finish) = series_controls(ui, true);
            let editor = ui.text_edit_singleline(&mut text);
            activated[1] |= next.clicked();
            activated[2] |= finish.clicked();
            match focus {
                Some(Focus::Next) => next.request_focus(),
                Some(Focus::Finish) => finish.request_focus(),
                Some(Focus::Editor) => editor.request_focus(),
                None => {}
            }
        });
        output.textures_delta.clear();
        activated
    }

    #[test]
    fn enter_advances_once_and_respects_the_focused_series_control() {
        for (focus, expected) in [
            (None, [true, false, false]),
            (Some(Focus::Next), [false, true, false]),
            (Some(Focus::Finish), [false, false, true]),
            (Some(Focus::Editor), [false, false, false]),
        ] {
            let ctx = Context::default();
            frame(&ctx, focus, vec![]);
            assert_eq!(frame(&ctx, None, vec![key(true, false)]), expected);
            assert_eq!(frame(&ctx, None, vec![key(true, true)]), [false; 3]);
            assert_eq!(frame(&ctx, None, vec![key(false, false)]), [false; 3]);
        }
    }
}
