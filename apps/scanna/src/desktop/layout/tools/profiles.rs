//! Keyboard-accessible profile settings share one native, non-blocking window.

mod defaults;
mod page_limits;
mod pair;
mod quality;
mod recognition;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod sane;
mod scan_limits;
#[cfg(test)]
mod tests;
mod timing;

use crate::desktop::{
    Workspace,
    layout::{FileMode, alt_shortcut, auxiliary},
    theme,
    worker::Operation,
    workspace::ProfileSection,
};
use defaults::*;
use eframe::egui;

pub(super) fn show(w: &mut Workspace, ui: &mut egui::Ui) {
    if !w.preferences.visible {
        w.preferences.languages = Default::default();
        w.preferences.timeouts = None;
        w.preferences.scan_limits = None;
        w.preferences.page_limits = None;
        w.preferences.sane_page_mib = None;
        w.preferences.opening_size = None;
        return;
    }
    let size = *w.preferences.opening_size.get_or_insert_with(|| {
        ui.ctx().input(|input| {
            let owner = input.viewport();
            let bounds = owner
                .outer_rect
                .or(owner.inner_rect)
                .unwrap_or_else(|| input.content_rect());
            opening_size(bounds.height())
        })
    });
    let close = auxiliary(ui, "Profiles and devices", size, |ui| content(w, ui));
    if close {
        w.preferences.visible = false;
    }
}

fn opening_size(parent_height: f32) -> [f32; 2] {
    use crate::desktop::layout::MIN_TOOL_HEIGHT;
    [
        WINDOW_SIZE[0],
        parent_height.clamp(MIN_TOOL_HEIGHT, WINDOW_SIZE[1]),
    ]
}

fn content(w: &mut Workspace, ui: &mut egui::Ui) {
    let editable = !w.scanner_busy() && w.scanner.series_pages().is_none();
    let was_devices = w.preferences.section == ProfileSection::Devices;
    let focus_reader = editable && alt_shortcut(ui, egui::Key::R);
    let focus_timeouts = editable && alt_shortcut(ui, egui::Key::W);
    let focus_limits = editable && alt_shortcut(ui, egui::Key::S);
    let focus_page = editable && alt_shortcut(ui, egui::Key::U);
    let focus_size = editable
        && cfg!(any(windows, target_os = "linux", target_os = "macos"))
        && alt_shortcut(ui, egui::Key::M);
    let quality_key = editable.then(|| quality::shortcut(ui)).flatten();
    if quality_key.is_some() {
        w.preferences.section = ProfileSection::Quality;
    }
    if focus_reader {
        w.preferences.section = ProfileSection::Recognition;
    }
    if focus_timeouts || focus_size || focus_limits || focus_page {
        w.preferences.section = ProfileSection::Devices;
    }
    if editable {
        if alt_shortcut(ui, egui::Key::O) {
            w.preferences.section = ProfileSection::Filing;
            w.open_files(FileMode::Folder, ui.ctx());
        }
        if alt_shortcut(ui, egui::Key::H) {
            w.preferences.section = ProfileSection::Devices;
            w.open_files(FileMode::Authorities, ui.ctx());
        }
        if alt_shortcut(ui, egui::Key::C) {
            w.preferences.section = ProfileSection::Devices;
            w.open_files(FileMode::Calibration, ui.ctx());
        }
        if alt_shortcut(ui, egui::Key::T) {
            w.preferences.section = ProfileSection::Recognition;
            w.open_files(FileMode::Reader, ui.ctx());
        }
        if alt_shortcut(ui, egui::Key::P) {
            w.preferences.section = ProfileSection::Automation;
            w.open_files(FileMode::Program, ui.ctx());
        }
    }
    ui.add_enabled_ui(editable, |ui| profile_name(w, ui));
    theme::separate_sections(ui);
    ui.horizontal_wrapped(|ui| {
        let tabs = [
            (ProfileSection::Filing, "Output"),
            (ProfileSection::Quality, "Quality"),
            (ProfileSection::Recognition, "Recognition"),
            (ProfileSection::Automation, "Automation"),
            (ProfileSection::Devices, "Devices"),
        ];
        let width: f32 = tabs
            .iter()
            .map(|(_, label)| theme::button_width(ui, label))
            .sum();
        let gap = ((ui.available_width() - width) / (tabs.len() - 1) as f32)
            .clamp(0., theme::SECTION_SPACE);
        ui.spacing_mut().item_spacing.x += gap;
        for (section, title) in tabs {
            let tab = theme::tab(ui, w.preferences.section == section, title);
            if section == ProfileSection::Quality {
                tab.clone()
                    .on_hover_text("Adjust JPEG XL, PDF and JPEG quality");
            }
            if section == ProfileSection::Recognition {
                tab.clone().on_hover_text("Choose the text reader");
            }
            if section == ProfileSection::Devices {
                tab.clone().on_hover_text(DEVICE_HINT);
            }
            if tab.clicked() {
                w.preferences.section = section;
            }
        }
    });
    if editable && was_devices && w.preferences.section != ProfileSection::Devices {
        finish_device_edits(w);
    }
    ui.add_space(theme::SECTION_SPACE + theme::ACTION_PADDING);
    let height = (ui.available_height() - theme::FIELD_HEIGHT - theme::SECTION_SPACE)
        .max(theme::FIELD_HEIGHT);
    ui.add_enabled_ui(editable, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(w.preferences.section)
            .animated(w.preferences.section != ProfileSection::Devices)
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| match w.preferences.section {
                ProfileSection::Filing => output(w, ui),
                ProfileSection::Quality => {
                    quality::show(ui, &mut w.scanner.options.export, quality_key)
                }
                ProfileSection::Recognition => {
                    ui.label(theme::emphasis("Text recognition"));
                    recognition::show(w, ui, focus_reader);
                }
                ProfileSection::Automation => automation(w, ui),
                ProfileSection::Devices => {
                    devices(w, ui, focus_timeouts);
                    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
                    sane::settings(ui, &mut w.preferences.sane_page_mib, focus_size);
                    scan_limits::settings(ui, &mut w.preferences.scan_limits, focus_limits);
                    page_limits::settings(ui, &mut w.preferences.page_limits, focus_page);
                }
            });
    });
    let status = if !editable {
        "Finish the current operation before changing settings."
    } else if w.preferences.read_only && w.preferences.notice.is_none() {
        "Settings for this session only. Saved profiles are read-only."
    } else if w.preferences.section == ProfileSection::Devices && w.preferences.notice.is_none() {
        DEVICE_HINT
    } else if w.preferences.notice.is_none() {
        "Save the source, crop areas, adjustments and output settings."
    } else {
        w.preferences.message()
    };
    let (undo, reload) = ui
        .horizontal(|ui| {
            let mut undo = false;
            let mut reload = false;
            if editable && w.preferences.stale {
                reload = ui.link("Reload list").clicked();
            } else if editable && let Some(name) = w.preferences.deleted_name() {
                undo = ui
                    .link("Undo deletion")
                    .on_hover_text(format!("Restore profile “{name}”"))
                    .clicked();
            }
            if editable && matches!(w.preferences.notice, Some(Err(_))) {
                theme::info(ui, Some(status));
            } else {
                ui.add(egui::Label::new(theme::muted(status)).truncate())
                    .on_hover_text(status);
            }
            (undo, reload)
        })
        .inner;
    if reload {
        w.preferences.refresh_list();
    } else if undo {
        w.undo_profile_deletion();
    }
}

// A section shortcut can remove the fields before they report lost focus.
fn finish_device_edits(w: &Workspace) {
    if let Some(limits) = w
        .preferences
        .page_limits
        .as_ref()
        .and_then(|draft| draft.limits().ok())
        && limits != scanna::PageLimits::current()
    {
        limits.apply();
    }
    if let Some(limits) = w
        .preferences
        .scan_limits
        .as_ref()
        .and_then(|draft| draft.limits().ok())
        && limits != scanna::ScanLimits::current()
    {
        limits.apply();
    }
    if let Some(limits) = w
        .preferences
        .timeouts
        .as_ref()
        .and_then(|draft| draft.limits())
        && limits != scanna::AirScanTimeouts::current()
    {
        limits.apply();
    }
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    if let Some(limit) = w.preferences.sane_page_mib.as_deref().and_then(sane::limit)
        && limit != scanna::SanePageLimit::current()
    {
        limit.apply();
    }
}

fn profile_name(w: &mut Workspace, ui: &mut egui::Ui) {
    let names = w
        .preferences
        .store
        .profiles
        .keys()
        .cloned()
        .collect::<Vec<_>>();

    theme::action_row(ui, |ui| {
        let name_label = ui.label("Profile name");
        let reserve = if names.is_empty() {
            theme::button_width(ui, "Save profile")
        } else {
            PICKER_WIDTH
                + ui.spacing().item_spacing.x
                + (theme::button_width(ui, "Update") + theme::button_width(ui, "Delete"))
                    .max(theme::button_width(ui, "Save profile"))
        };
        let width = (ui.available_width() - reserve - ui.spacing().item_spacing.x).min(NAME_WIDTH);
        ui.add(theme::field(&mut w.preferences.name).desired_width(width))
            .labelled_by(name_label.id);
        if !names.is_empty() {
            egui::ComboBox::from_id_salt("saved-profile")
                .width(PICKER_WIDTH)
                .selected_text("Load…")
                .show_ui(ui, |ui| {
                    for name in names {
                        let active = w.preferences.store.active.as_ref() == Some(&name);
                        if ui.selectable_label(active, &name).clicked() {
                            w.apply_profile(&name, ui.ctx());
                            ui.close();
                        }
                    }
                });
        }
        let name = w.preferences.name.trim().to_owned();
        let exists = w.preferences.store.profiles.contains_key(&name);
        if ui
            .add_enabled(
                !w.preferences.read_only && !name.is_empty() && !w.scanner_busy(),
                theme::button(if exists { "Update" } else { "Save profile" }),
            )
            .clicked()
        {
            w.save_profile();
        }
        if exists && !w.preferences.read_only && ui.add(theme::quiet("Delete")).clicked() {
            w.delete_profile(&name);
        }
    });
}

fn output(w: &mut Workspace, ui: &mut egui::Ui) {
    ui.label(theme::emphasis("Output folder"));
    let mut browse = false;
    let plan = &mut w.scanner.options.output;
    ui.checkbox(
        &mut plan.automatic,
        "Save after a scan or at the end of a series",
    );
    theme::action_row(ui, |ui| {
        let choose = ui
            .add(theme::tool(
                theme::Icon::Open,
                theme::cue(ui, "Choose folder", egui::Key::O),
            ))
            .on_hover_text("Choose an output folder");
        browse = choose.clicked();
        let label = if plan.directory.as_os_str().is_empty() {
            "No folder selected".into()
        } else {
            plan.directory.display().to_string()
        };
        ui.add(egui::Label::new(theme::muted(&label)).truncate())
            .on_hover_text(label);
    });
    theme::separate_sections(ui);
    let template = ui
        .horizontal(|ui| {
            ui.label(theme::heading(ui, "Filename template", egui::Key::N))
                .id
        })
        .inner;
    let field = ui
        .add(
            theme::field(&mut plan.template)
                .id_salt("output-template")
                .desired_width(f32::INFINITY)
                .hint_text("Enter a template"),
        )
        .labelled_by(template);
    if alt_shortcut(ui, egui::Key::N) {
        field.request_focus();
        field.scroll_to_me(None);
    }
    let missing_folder = plan.automatic && plan.directory.as_os_str().is_empty();
    let profile = w.output_profile();
    let example = profile.preview_path(w.output_selection(), &w.output_profile_name());
    theme::action_row(ui, |ui| {
        let message = match (missing_folder, example.is_err()) {
            (true, true) => Some("Choose an output folder and check the filename template."),
            (true, false) => Some("Choose a folder for automatic output."),
            (false, true) => Some("Check the filename fields and folder separators."),
            _ => None,
        };
        if let Some(message) = message {
            theme::info(ui, Some(message));
        }
        if let Ok(path) = example {
            let text = format!("Example   {}", path.display());
            ui.add(egui::Label::new(theme::muted(&text)).truncate())
                .on_hover_text(format!(
                    "{text}\nThe final name depends on recognized text and existing files."
                ));
        }
    });
    theme::separate_sections(ui);
    let batch = &mut w.scanner.options.batch;
    ui.horizontal(|ui| {
        let split = ui.checkbox(
            &mut batch.per_group,
            theme::cue(ui, "Separate document for each group", egui::Key::G),
        );
        if alt_shortcut(ui, egui::Key::G) {
            batch.per_group = !batch.per_group;
            split.request_focus();
            split.scroll_to_me(None);
        }
    });
    theme::action_row(ui, |ui| {
        let label = ui.label("Pages per file");
        ui.add(egui::DragValue::new(&mut batch.max_pages))
            .labelled_by(label.id);
        ui.label(theme::muted("0 for unlimited"));
    });
    theme::separate_sections(ui);
    egui::CollapsingHeader::new("Naming fields, contact sheet and extra formats").show(ui, |ui| {
        ui.label(theme::muted(
            "Use / for a subfolder, as in {type}/{doc_date:%d.%m.%Y} {sender} {counter:03}",
        ));
        ui.label(theme::muted(
            "Fields include {date}, {time}, {datetime}, {year}, {month}, {day}, {group}, {page}, {pages}, {profile}, {scanner}, {title} and {suggested}.",
        ));
        let mut contact = batch.contact_sheet.is_some();
        if ui
            .checkbox(&mut contact, "Add a numbered PNG contact sheet")
            .on_hover_text("Use the final crops and rotations. Each group starts a new sheet.")
            .changed()
        {
            batch.contact_sheet = contact.then(scanna::ContactSheet::default);
        }
        if let Some(grid) = &mut batch.contact_sheet {
            ui.horizontal_wrapped(|ui| {
                ui.label("Columns");
                ui.add(
                    egui::DragValue::new(&mut grid.columns)
                        .range(1..=scanna::ContactSheet::MAX_COLUMNS),
                );
                ui.label("Rows");
                ui.add(
                    egui::DragValue::new(&mut grid.rows).range(1..=scanna::ContactSheet::MAX_ROWS),
                );
                ui.label(theme::muted(format!(
                    "Up to {} pages per sheet",
                    grid.capacity()
                )));
            });
        }
        ui.label(theme::muted("Also save"));
        ui.horizontal_wrapped(|ui| {
            for format in scanna::ExportFormat::ALL {
                if format.extension() == w.export_format.extension() {
                    continue;
                }
                let mut selected = batch.copies.contains(&format);
                if ui.toggle_value(&mut selected, format.label()).changed() {
                    batch.copies.retain(|f| f.extension() != format.extension());
                    if selected {
                        batch.copies.push(format);
                    }
                }
            }
        });
    });

    if browse {
        w.open_files(FileMode::Folder, ui.ctx());
    }
}

fn automation(w: &mut Workspace, ui: &mut egui::Ui) {
    super::naming::settings(w, ui);
    theme::separate_sections(ui);
    ui.label(theme::emphasis("After saving"));
    let program = &mut w.scanner.options.export.after_save;
    ui.label(theme::muted(
        "A trusted program receives each saved file as its only argument.",
    ));
    if let Some(path) = program.as_ref() {
        ui.add(egui::Label::new(path.display().to_string()).truncate())
            .on_hover_text(path.display().to_string());
    }
    let select = ui
        .horizontal(|ui| {
            let select = ui
                .add(theme::quiet(theme::cue(
                    ui,
                    "Choose program…",
                    egui::Key::P,
                )))
                .on_hover_text("Choose program")
                .clicked();
            if program.is_some() && ui.add(theme::quiet("Disable")).clicked() {
                *program = None;
            }
            select
        })
        .inner;
    if select {
        w.open_files(FileMode::Program, ui.ctx());
    }
}

fn devices(w: &mut Workspace, ui: &mut egui::Ui, focus_timeouts: bool) {
    let mut connect = false;
    let mut discover = false;
    let title = ui.label(theme::emphasis("AirScan address"));
    theme::action_row(ui, |ui| {
        let address_width = ui.available_width()
            - theme::button_width(ui, "Connect")
            - theme::button_width(ui, "Discover")
            - ui.spacing().item_spacing.x;
        ui.add(
            theme::field(&mut w.preferences.address)
                .hint_text("https://scanner.local/eSCL")
                .desired_width(address_width),
        )
        .labelled_by(title.id);
        connect = ui
            .add_enabled(
                !w.scanner_busy() && !w.preferences.address.trim().is_empty(),
                theme::button("Connect"),
            )
            .clicked();
        discover = ui
            .add_enabled(!w.scanner_busy(), theme::quiet("Discover"))
            .clicked();
    });
    ui.horizontal(|ui| {
        let path = scanna::Scanner::airscan_trust();
        let label = if path.is_some() {
            "Change HTTPS authorities…"
        } else {
            "Load HTTPS authorities…"
        };
        if ui
            .add(theme::quiet(theme::cue(ui, label, egui::Key::H)))
            .on_hover_text("Check a private AirScan authority list for this session")
            .clicked()
        {
            w.open_files(FileMode::Authorities, ui.ctx());
        }
        if let Some(path) = path {
            if ui
                .add(theme::quiet("Clear"))
                .on_hover_text("Restore standard HTTPS roots")
                .clicked()
            {
                scanna::Scanner::clear_airscan_trust();
                w.preferences.notice = Some(Ok("Standard HTTPS roots restored.".into()));
            }
            ui.add(
                egui::Label::new(theme::muted(
                    path.file_name().unwrap_or_default().to_string_lossy(),
                ))
                .truncate(),
            )
            .on_hover_text(path.display().to_string());
        }
    });
    for endpoint in w.preferences.store.network.clone() {
        ui.horizontal(|ui| {
            if ui.small_button("Forget").clicked() {
                let mut store = w.preferences.store.clone();
                store.network.retain(|url| url != &endpoint);
                if w.persist(store) {
                    w.refresh_scanners(ui.ctx());
                }
            }
            ui.add(egui::Label::new(endpoint).truncate());
        });
    }

    theme::separate_sections(ui);
    let active = scanna::AirScanTimeouts::current();
    let draft = w.preferences.timeouts.get_or_insert_with(|| active.into());
    if let Some(limits) = timing::show(ui, draft, active, focus_timeouts) {
        limits.apply();
    }
    // A click can commit a pending time limit and start a query in the same frame.
    if connect {
        w.add_endpoint(ui.ctx());
    } else if discover {
        w.preferences.visible = false;
        w.discover_network(ui.ctx());
    }

    theme::separate_sections(ui);
    ui.label(theme::emphasis("Scanner color correction"));
    ui.horizontal_wrapped(|ui| {
        let loaded = w.scanner.options.cleanup.color_profile.is_some();
        let label = if loaded {
            "Change color profile…"
        } else {
            "Load color profile…"
        };
        if ui
            .add(theme::quiet(theme::cue(ui, label, egui::Key::C)))
            .clicked()
        {
            w.open_files(FileMode::Calibration, ui.ctx());
        }
        if loaded {
            ui.label("RGB correction enabled");
            if ui.add(theme::quiet("Remove")).clicked() {
                w.scanner.options.cleanup.color_profile = None;
                w.preferences.notice = Some(Ok("Color correction removed.".into()));
            }
        } else {
            ui.label(theme::muted("JSON matrix or RGB patch pairs"));
        }
    });
    theme::separate_sections(ui);
    ui.label(theme::emphasis("Scanner maintenance"));
    let Some(scanner) = w.scanner.selected_device() else {
        ui.label(theme::muted("Choose a scanner on the Capture tab."));
        return;
    };
    if !scanner.can_query_maintenance() {
        ui.label(theme::muted(
            "Maintenance is unavailable for this connection.",
        ));
        return;
    }
    let mut request = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(&scanner.label);
        if ui.add(theme::quiet("Check available actions")).clicked() {
            request = Some(Operation::Maintenance(scanner.clone(), None));
        }
        if let Some((id, choices)) = &w.preferences.maintenance
            && id == &scanner.id
        {
            for action in choices {
                if ui.add(theme::quiet(action.label())).clicked() {
                    request = Some(Operation::Maintenance(scanner.clone(), Some(*action)));
                }
            }
        }
    });
    ui.label(theme::muted(
        "Follow the scanner’s instructions before starting maintenance.",
    ));
    if let Some(request) = request {
        w.start(request, ui.ctx());
    }
}
