mod area;
pub(in crate::desktop) use area::AreaDraft;
pub(super) use area::show as area_window;
mod defaults;
mod next_group;
pub(super) use next_group::show as group_window;
mod series;
use crate::desktop::theme::Icon;
use defaults::*;

use eframe::egui;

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
        ui.spacing_mut().item_spacing.x = f32::from(theme::PADDING);
        if theme::tab(ui, !workspace.edits.adjusting, "Capture").clicked() {
            workspace.edits.adjusting = false;
            workspace.edits.focus_curve = false;
        }
        if theme::tab(ui, workspace.edits.adjusting, "Adjust").clicked() {
            workspace.edits.adjusting = true;
        }
    });
    theme::separate_sections(ui);
    // A longer list of controls can introduce a scrollbar after a lookup.
    let settings_width = ui.available_width() - ui.spacing().scroll.allocated_width();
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
            ui.set_width(settings_width);
            let tall = ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT;
            ui.spacing_mut().item_spacing = egui::vec2(
                theme::SECTION_SPACE + theme::ACTION_PADDING,
                theme::ACTION_PADDING,
            );
            device(workspace, ui, settings_enabled);
            if workspace.scanner.devices.is_empty()
                && !workspace.scanner.source_pending()
                && ui
                    .add_enabled(settings_enabled, egui::Link::new("Try a sample scan"))
                    .clicked()
            {
                workspace.choose_sample(ui.ctx());
            }
            ui.add_enabled_ui(settings_enabled, |ui| {
                if tall {
                    ui.add_space(theme::SECTION_SPACE + theme::ACTION_PADDING);
                }
                ui.scope(|ui| settings(workspace, ui));
                ui.add_space(if tall {
                    f32::from(theme::PADDING)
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
    let Some(source) = scanner.displayed_source() else {
        group_editor(ui, &mut scanner.options.group);
        return;
    };
    if !source.feeder {
        let file = scanner
            .displayed_device()
            .is_some_and(scanner::Scanner::is_file);
        let tall = ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT;
        let separate_group = file || tall;
        if separate_group {
            if file {
                next_group::file_group(ui, &mut scanner.options);
            } else {
                group_editor(ui, &mut scanner.options.group);
            }
            if tall {
                theme::separate_groups(ui);
                ui.label(theme::emphasis("Series settings").heading());
            }
            ui.add_space(theme::SECTION_SPACE);
        }
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width()
            - (SERIES_COLUMNS - 1) as f32 * gap
            - SERIES_TIME_WIDTH
            - CAPTURE_LIMIT_WIDTH)
            .max(MINIMUM_GROUP_WIDTH);
        ui.horizontal_top(|ui| {
            if !separate_group {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    group_editor(ui, &mut scanner.options.group);
                });
            }
            let column_width = (ui.available_width() - gap) / COMPACT_COLUMNS as f32;
            ui.vertical(|ui| {
                let width = if separate_group { column_width } else { SERIES_TIME_WIDTH };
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
                let width = if separate_group { column_width } else { CAPTURE_LIMIT_WIDTH };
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
    if ui.ctx().viewport_rect().height() >= ROOMY_HEIGHT {
        group_editor(ui, &mut scanner.options.group);
        theme::separate_groups(ui);
        if ui.ctx().viewport_rect().height() >= FEEDER_HEADING_MIN_WINDOW_HEIGHT {
            ui.label(theme::emphasis("Feeder settings").heading());
            ui.add_space(theme::SECTION_SPACE);
        }
    }
    ui.add_enabled_ui(!scanner.source_pending(), |ui| {
        feeder_controls(workspace, ui)
    });
}

fn feeder_controls(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let scanner = &mut workspace.scanner;
    let sides = if scanner.displays_duplex() {
        DUPLEX_FACES
    } else {
        1
    };
    let mut sheets = scanner.page_limit / sides;
    // A zero interval means manual on glass, but the feeder always waits at least one second.
    let mut delay = scanner.options.interval_seconds.max(1);
    let batches = &mut scanner.options.batch.feeder_limit;
    let width = (ui.available_width() - (SERIES_COLUMNS - 1) as f32 * ui.spacing().item_spacing.x)
        / SERIES_COLUMNS as f32;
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
    let mut changed = [false; SERIES_COLUMNS];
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

fn device(workspace: &mut Workspace, ui: &mut egui::Ui, enabled: bool) {
    let mut refresh = false;
    let label = ui
        .horizontal(|ui| {
            let label = ui.label(theme::emphasis("Scanner").heading());
            let status = &workspace.scanner.status;
            if let Some(worker) = &workspace.scanner_worker {
                let slot = theme::info(ui, None).on_hover_text(worker.label());
                let bounds = egui::Rect::from_center_size(
                    slot.rect.center(),
                    egui::Vec2::splat(BUSY_INDICATOR),
                );
                egui::Spinner::new().paint_at(ui, bounds);
            } else if !status.details.is_empty() {
                let mut help = status.text.clone();
                if !status.guidance.is_empty() {
                    help.push('\n');
                    help.push_str(status.guidance);
                }
                help.push_str("\nActivate for scanner details.");
                if theme::info(ui, Some(&help)).clicked() {
                    chrome::scanner_details(workspace, ui.ctx());
                }
            } else if !scanner::AVAILABLE {
                theme::info(ui, Some("Direct scanning is unavailable on this platform."));
            } else {
                let explanation = (!status.text.is_empty()).then_some(status.text.as_str());
                theme::info(ui, explanation);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                refresh = ui
                    .add_enabled(enabled, theme::quiet("Refresh"))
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
    ui.add_enabled_ui(enabled && !workspace.scanner.devices.is_empty(), |ui| {
        let offline;
        let name = if let Some(device) = workspace.scanner.selected_device() {
            device.label.as_str()
        } else if let Some(device) = workspace.scanner.displayed_device() {
            offline = format!("Offline · {}", device.label);
            &offline
        } else {
            "No scanner selected"
        };
        egui::ComboBox::from_id_salt("scanner-device")
            .width(ui.available_width())
            .selected_text(name)
            .truncate()
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for (index, scanner) in workspace.scanner.devices.iter().enumerate() {
                    ui.selectable_value(&mut selected, Some(index), &scanner.label);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(name);
    });
    if selected != workspace.scanner.device
        && let Some(index) = selected
    {
        workspace.choose_scanner(index, ui.ctx());
    }
}

fn source_label(workspace: &mut Workspace, ui: &mut egui::Ui) -> egui::Response {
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
            if !workspace.scanner.displays_duplex() {
                return label;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if workspace.scanner.source_pending() {
                    ui.disable();
                }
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
    let scanner = &workspace.scanner;
    if scanner
        .displayed_device()
        .is_some_and(scanner::Scanner::is_file)
        && let Some(source) = scanner.displayed_source()
    {
        if scanner.source_pending() {
            ui.disable();
        }
        ui.label(theme::muted(&source.label));
        theme::separate_sections(ui);
        area::control(workspace, ui);
        return;
    }
    let label = source_label(workspace, ui);
    let mut selected = workspace.scanner.source;
    let choices = &workspace.scanner.sources;
    let source = workspace.scanner.selected_source();
    ui.add_enabled_ui(!choices.is_empty(), |ui| {
        let hint = if !choices.is_empty() {
            "Choose a source"
        } else if workspace.scanner_worker.is_some() {
            "Checking sources…"
        } else if workspace.scanner.source_pending() {
            "Source unavailable"
        } else {
            "No source selected"
        };
        let name = source.map_or(hint, |source| source.label.as_str());
        egui::ComboBox::from_id_salt("scanner-source")
            .width(ui.available_width())
            .selected_text(name)
            .truncate()
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for (index, source) in choices.iter().enumerate() {
                    ui.selectable_value(&mut selected, Some(index), &source.label);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(name);
    });
    if selected != workspace.scanner.source
        && let Some(index) = selected
    {
        workspace.select_source(index);
    }
    // A previous mode can describe the fields but cannot supply a new scan request.
    let source = workspace.scanner.displayed_source();
    if workspace.scanner.source_pending() {
        ui.disable();
    }
    let mut settings = workspace.scanner.settings;
    let [resolution, color, brightness, contrast] = &mut settings;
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
        ui.horizontal_top(|ui| {
            let width = ui.available_width() - ui.spacing().item_spacing.x;
            let equal = width / COMPACT_COLUMNS as f32;
            // Keep both fields stationary when a longer color name replaces RGB.
            if equal < COMPACT_COLOR_WIDTH + theme::SECTION_SPACE {
                ui.spacing_mut().button_padding.x = theme::ITEM_SPACE;
                ui.spacing_mut().icon_width = COMPACT_ARROW_WIDTH;
            }
            let resolution_changed = ui
                .vertical(|ui| {
                    ui.set_width(width - equal.max(COMPACT_COLOR_WIDTH));
                    resolution_field(ui)
                })
                .inner;
            resolution_changed | ui.vertical(color_field).inner
        })
        .inner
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
    if tall {
        theme::separate_sections(ui);
    }
    if source.is_some() {
        area::control(workspace, ui);
    } else {
        ui.horizontal(|ui| {
            ui.label(theme::emphasis("Scan area"));
            ui.label(theme::muted("Unavailable"));
        });
    }
    if changed && workspace.scanner.selected_source().is_some() {
        workspace.scanner.settings = settings;
        workspace.scan_settings_changed();
    }
}

fn compact_label(label: &str) -> &str {
    match label {
        "Grayscale (16-bit)" => "Gray 16-bit",
        "RGB (16-bit)" => "RGB 16-bit",
        "Black and white" => "B&W",
        "Dithered black and white" => "B&W dither",
        "Dithered color" => "Color dither",
        "Threshold color" => "Threshold",
        "Driver-specific color" => "Custom",
        value => value
            .strip_prefix("Color (")
            .and_then(|mode| mode.strip_suffix(')'))
            .unwrap_or(value),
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
                compact_label(&full)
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
                theme::slider(
                    ui,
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
    button: impl egui::Widget,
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

fn cancel_label(canceling: bool) -> &'static str {
    if canceling {
        "Canceling…"
    } else {
        "Cancel scan"
    }
}

fn series_controls(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    series::progress(workspace, ui, active);
    let (next, finish) = series_buttons(
        ui,
        active && workspace.scanner.group_draft.is_none(),
        workspace.can_finish_series(),
        workspace.series_finish_label(),
    );
    if next.clicked() {
        workspace.run_scan(false, ui.ctx());
    } else if finish.clicked() {
        workspace.end_series(ui.ctx());
    }
}

fn series_buttons(
    ui: &mut egui::Ui,
    can_scan: bool,
    can_finish: bool,
    finish_label: &str,
) -> (egui::Response, egui::Response) {
    let size = egui::vec2(ui.available_width(), theme::CONTROL_HEIGHT);
    let next = scan_button(
        ui,
        "next-series-page",
        can_scan,
        theme::primary(ui, "Scan now").min_size(size),
    );
    let finish = scan_button(
        ui,
        "finish-series",
        can_finish,
        theme::button(finish_label).min_size(size),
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
    if workspace.series().is_some() {
        series_controls(workspace, ui, active);
        return;
    }
    if let Some(transfer) = &workspace.scanner.transfer {
        let canceling = transfer.cancellation_requested();
        let cancel = theme::button(cancel_label(canceling))
            .min_size(egui::vec2(ui.available_width(), theme::CONTROL_HEIGHT));
        if scan_button(ui, "cancel-scan", !canceling, cancel).clicked() {
            workspace.cancel_scan();
        }
        return;
    }
    // Allow two equal actions to fit even when the sidebar is dragged to its minimum.
    ui.spacing_mut().button_padding.x = ui.spacing().button_padding.y;
    let feeder = workspace
        .scanner
        .displayed_source()
        .is_some_and(|source| source.feeder);
    if feeder {
        theme::action_row(ui, |ui| {
            if ui.ctx().viewport_rect().height() < ROOMY_HEIGHT {
                let label = ui.label(theme::emphasis("Group"));
                let width = ui.available_width() - PROFILE_WIDTH - f32::from(theme::PADDING);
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
                ui.label(theme::muted(if workspace.scanner.displays_duplex() {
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
            let source = workspace.scanner.selected_source();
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
            active && workspace.scanner.request(false).is_some(),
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
            active
                && (workspace.scanner.can_repeat_feeder() || workspace.scanner.can_start_series()),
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
            let (next, finish) = series_buttons(ui, true, true, "Finish series");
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
