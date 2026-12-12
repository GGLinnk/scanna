//! Keyboard-accessible profile settings share one native, non-blocking window.

mod defaults;
#[cfg(test)]
mod tests;

use crate::desktop::{
    Workspace,
    layout::{FileMode, auxiliary},
    theme,
    worker::Operation,
    workspace::ProfileSection,
};
use defaults::*;
use eframe::egui;

pub(super) fn show(w: &mut Workspace, ui: &mut egui::Ui) {
    if !w.preferences.visible {
        return;
    }
    let close = auxiliary(ui, "Profiles and devices", WINDOW_SIZE, |ui| content(w, ui));
    if close {
        w.preferences.visible = false;
    }
}

fn content(w: &mut Workspace, ui: &mut egui::Ui) {
    let editable = !w.scanner_busy() && w.scanner.series_pages().is_none();
    if editable {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::O)) {
            w.preferences.section = ProfileSection::Filing;
            w.open_files(FileMode::Folder, ui.ctx());
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::H)) {
            w.preferences.section = ProfileSection::Devices;
            w.open_files(FileMode::Authorities, ui.ctx());
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::C)) {
            w.preferences.section = ProfileSection::Devices;
            w.open_files(FileMode::Calibration, ui.ctx());
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::T)) {
            w.preferences.section = ProfileSection::Recognition;
            w.open_files(FileMode::Reader, ui.ctx());
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::P)) {
            w.preferences.section = ProfileSection::Automation;
            w.open_files(FileMode::Program, ui.ctx());
        }
    }
    ui.add_enabled_ui(editable, |ui| profile_name(w, ui));
    theme::separate_sections(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SECTION_SPACE * 2.;
        for (section, title) in [
            (ProfileSection::Filing, "Output"),
            (ProfileSection::Recognition, "Recognition"),
            (ProfileSection::Automation, "Automation"),
            (ProfileSection::Devices, "Devices"),
        ] {
            if theme::tab(ui, w.preferences.section == section, title).clicked() {
                w.preferences.section = section;
            }
        }
    });
    ui.add_space(theme::SECTION_SPACE + theme::ACTION_PADDING);
    let height = (ui.available_height() - theme::FIELD_HEIGHT - theme::SECTION_SPACE)
        .max(theme::FIELD_HEIGHT);
    ui.add_enabled_ui(editable, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(w.preferences.section)
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| match w.preferences.section {
                ProfileSection::Filing => output(w, ui),
                ProfileSection::Recognition => {
                    ui.label(theme::emphasis("Text recognition"));
                    recognition(w, ui);
                }
                ProfileSection::Automation => automation(w, ui),
                ProfileSection::Devices => devices(w, ui),
            });
    });
    let status = if !editable {
        "Finish the current operation before changing settings."
    } else if w.preferences.read_only && w.preferences.message.is_empty() {
        "Settings for this session only. Saved profiles are read-only."
    } else if w.preferences.message.is_empty() {
        "Save the source, crop areas, adjustments and output settings."
    } else {
        &w.preferences.message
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
            ui.add(egui::Label::new(theme::muted(status)).truncate())
                .on_hover_text(status);
            (undo, reload)
        })
        .inner;
    if reload {
        w.preferences.refresh_list();
    } else if undo {
        w.undo_profile_deletion();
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
    ui.horizontal(|ui| {
        let choose = ui
            .add(theme::tool(theme::Icon::Open, "Choose folder"))
            .on_hover_text("Choose an output folder (Alt+O)");
        browse = choose.clicked();
        let label = if plan.directory.as_os_str().is_empty() {
            "No folder selected".into()
        } else {
            plan.directory.display().to_string()
        };
        ui.add(egui::Label::new(theme::muted(&label)).truncate())
            .on_hover_text(label);
    });
    theme::separate_groups(ui);
    let template = ui.label(theme::emphasis("Filename template"));
    ui.add(
        theme::field(&mut plan.template)
            .desired_width(f32::INFINITY)
            .hint_text("Enter a template"),
    )
    .labelled_by(template.id);
    if plan.automatic && plan.directory.as_os_str().is_empty() {
        ui.colored_label(
            theme::palette(ui.ctx()).error,
            "Choose a folder for automatic output.",
        );
    }
    let profile = w.output_profile();
    match profile.preview_path(w.output_selection(), &w.output_profile_name()) {
        Ok(path) => {
            let text = format!("Example   {}", path.display());
            ui.add(egui::Label::new(theme::muted(&text)).truncate())
                .on_hover_text(format!(
                    "{text}\nThe final name depends on recognized text and existing files."
                ));
        }
        Err(_) => {
            ui.colored_label(
                theme::palette(ui.ctx()).error,
                "Check the filename fields and folder separators.",
            );
        }
    }
    egui::CollapsingHeader::new("Folders and batch formats").show(ui, |ui| {
        ui.label(theme::muted(
            "Use / for a subfolder, as in {type}/{doc_date:%d.%m.%Y} {sender} {counter:03}",
        ));
        ui.label(theme::muted(
            "Fields include {date}, {time}, {datetime}, {year}, {month}, {day}, {group}, {page}, {pages}, {profile}, {scanner}, {title} and {suggested}.",
        ));
        let batch = &mut w.scanner.options.batch;
        ui.checkbox(&mut batch.per_group, "Separate document for each group");
        ui.horizontal(|ui| {
            ui.label("Pages per file");
            ui.add(egui::DragValue::new(&mut batch.max_pages).range(0..=99999));
            ui.label(theme::muted("0 for unlimited"));
        });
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
                .add(theme::quiet("Choose program…"))
                .on_hover_text("Choose program (Alt+P)")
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

fn devices(w: &mut Workspace, ui: &mut egui::Ui) {
    ui.label(theme::emphasis("AirScan"));
    theme::action_row(ui, |ui| {
        ui.add(
            theme::field(&mut w.preferences.address)
                .hint_text("https://scanner.local/eSCL")
                .desired_width(262.),
        );
        if ui
            .add_enabled(
                !w.scanner_busy() && !w.preferences.address.trim().is_empty(),
                theme::button("Connect"),
            )
            .clicked()
        {
            w.add_endpoint(ui.ctx());
        }
        if ui
            .add_enabled(!w.scanner_busy(), theme::quiet("Discover"))
            .clicked()
        {
            w.preferences.visible = false;
            w.discover_network(ui.ctx());
        }
    });
    ui.horizontal(|ui| {
        let path = scanna::Scanner::airscan_trust();
        let label = if path.is_some() {
            "Change HTTPS authorities…"
        } else {
            "Load HTTPS authorities…"
        };
        if ui
            .add(theme::quiet(label))
            .on_hover_text("Check a private AirScan authority list for this session (Alt+H)")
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
                w.preferences.message = "Standard HTTPS roots restored.".into();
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
    ui.label(theme::emphasis("Scanner color correction"));
    ui.horizontal_wrapped(|ui| {
        let loaded = w.scanner.options.cleanup.color_profile.is_some();
        let label = if loaded {
            "Change color profile…"
        } else {
            "Load color profile…"
        };
        if ui.add(theme::quiet(label)).on_hover_text("Alt+C").clicked() {
            w.open_files(FileMode::Calibration, ui.ctx());
        }
        if loaded {
            ui.label("RGB correction enabled");
            if ui.add(theme::quiet("Remove")).clicked() {
                w.scanner.options.cleanup.color_profile = None;
                w.preferences.message = "Color correction removed.".into();
            }
        } else {
            ui.label(theme::muted("JSON matrix or RGB patch pairs"));
        }
    });
    theme::separate_sections(ui);
    ui.label(theme::emphasis("Scanner maintenance"));
    let Some(scanner) = w.scanner.devices.get(w.scanner.device) else {
        ui.label(theme::muted("Choose a scanner on the Capture tab."));
        return;
    };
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

fn recognition(w: &mut Workspace, ui: &mut egui::Ui) {
    use scanna::OcrProvider;

    let settings = &mut w.scanner.options.export;
    let reader = &mut settings.recognition;
    let mut use_pack = false;
    let previous = reader.provider;
    ui.horizontal_wrapped(|ui| {
        ui.label("Reader");
        ui.selectable_value(&mut reader.provider, OcrProvider::Bundled, "Bundled");
        ui.selectable_value(&mut reader.provider, OcrProvider::Block, "5×7");
        ui.selectable_value(&mut reader.provider, OcrProvider::Automatic, "Automatic");
        ui.add_enabled_ui(cfg!(any(windows, target_os = "macos")), |ui| {
            ui.selectable_value(&mut reader.provider, OcrProvider::System, "System only");
        });
        use_pack = ui
            .selectable_label(reader.provider == OcrProvider::Pack, "Installed pair")
            .on_hover_text("Check and use the latest installed models (Alt+I)")
            .clicked()
            || ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::I));
    });
    let tesseract = reader.provider == OcrProvider::Tesseract;
    if previous != reader.provider
        && (matches!(reader.provider, OcrProvider::Block | OcrProvider::Bundled)
            || matches!(previous, OcrProvider::Pack | OcrProvider::Tesseract))
    {
        reader.language.clear();
    }
    let choose = ui
        .horizontal(|ui| {
            let click = ui
                .add(theme::quiet(if tesseract {
                    "Change Tesseract…"
                } else {
                    "Choose Tesseract…"
                }))
                .on_hover_text("Use an installed executable (Alt+T)")
                .clicked();
            if tesseract {
                ui.add(
                    egui::Label::new(theme::muted(reader.tesseract.display().to_string()))
                        .truncate(),
                )
                .on_hover_text(reader.tesseract.display().to_string());
            }
            click
        })
        .inner;
    let help = match reader.provider {
        OcrProvider::Tesseract => "The selected program reads the visible image locally.",
        OcrProvider::Bundled => "Offline models work best with printed English.",
        OcrProvider::Block => "Read separated 5×7 capitals and digits on a light background.",
        OcrProvider::Pack => "Scanna verifies both local models before use.",
        OcrProvider::Automatic => "Try the system reader first, then use the bundled models.",
        OcrProvider::System => "Stop if the system reader or language is unavailable.",
    };
    ui.label(theme::muted(help));
    if reader.provider == OcrProvider::Pack
        && let Some(pack) = &reader.pack
    {
        let [detector, recognizer] = pack.digests();
        ui.label(theme::muted(format!(
            "Detector {:.10} · Recognizer {:.10}",
            detector, recognizer
        )))
        .on_hover_text(format!(
            "Detector SHA-256 {detector}\nRecognizer SHA-256 {recognizer}"
        ));
    }
    if !matches!(
        reader.provider,
        OcrProvider::Bundled | OcrProvider::Block | OcrProvider::Pack
    ) {
        ui.horizontal(|ui| {
            ui.label("Language");
            ui.add(
                theme::field(&mut reader.language)
                    .desired_width(140.)
                    .hint_text(if tesseract {
                        "Default"
                    } else {
                        "System default"
                    }),
            );
            if reader.valid() {
                ui.label(theme::muted(if tesseract {
                    "e.g. fra+eng"
                } else {
                    "e.g. fr-FR"
                }));
            } else {
                ui.colored_label(
                    theme::palette(ui.ctx()).error,
                    if tesseract {
                        "Use a code like fra."
                    } else {
                        "Use a tag like fr-FR."
                    },
                );
            }
        });
    }
    theme::separate_sections(ui);
    quality(ui, &mut settings.jpeg_quality);
    if choose {
        w.open_files(FileMode::Reader, ui.ctx());
    } else if use_pack {
        w.start(
            Operation::OcrPack {
                config: w.preferences.config.clone(),
                install: None,
            },
            ui.ctx(),
        );
    }
}

fn quality(ui: &mut egui::Ui, value: &mut Option<u8>) {
    ui.label(theme::emphasis("PDF and JPEG quality"));
    let mut enabled = value.is_some();
    let shortcut = ui.is_enabled()
        && !ui.ctx().any_popup_open()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::J));
    let change = ui
        .checkbox(&mut enabled, RECOMPRESS)
        .on_hover_text("Toggle JPEG recompression (Alt+J)")
        .changed();
    if change || shortcut {
        *value = value
            .is_none()
            .then_some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY);
    }
    if let Some(level) = value {
        theme::action_row(ui, |ui| {
            let label = ui.label("JPEG quality");
            ui.add(egui::Slider::new(level, 1..=100))
                .labelled_by(label.id);
        });
        ui.label(theme::muted(
            "Even at 100, JPEG reduces 16-bit pages to 8 bits.",
        ));
    } else {
        ui.label(theme::muted(
            "PDF keeps grayscale and 16-bit detail without loss.",
        ));
        ui.label(theme::muted("Original JPEGs are reused when possible."));
    }
}
