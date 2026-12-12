mod color;
mod naming;
use crate::desktop::{Workspace, theme};
use eframe::egui::{self, RichText};
use scanna::{Cleanup, Tone};

pub(super) fn adjustments(w: &mut Workspace, ui: &mut egui::Ui) {
    let active = w.worker.is_none() && w.scanner.series_pages().is_none();
    ui.add_enabled_ui(active, |ui| {
        let cleanup = &mut w.scanner.options.cleanup;
        ui.label(RichText::new("Color treatment").strong());
        ui.horizontal_wrapped(|ui| {
            for (tone, label) in [
                (Tone::Color, "Color"),
                (Tone::Gray, "Gray"),
                (Tone::Document, "Paper"),
                (Tone::Negative, "Negative"),
                (Tone::Sepia, "Sepia"),
                (Tone::Blue, "Blue"),
            ] {
                ui.selectable_value(&mut cleanup.tone, tone, label);
            }
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 54.).max(60.);
        ui.label(theme::muted("Brightness"));
        ui.add(egui::Slider::new(
            &mut cleanup.brightness,
            -Cleanup::MAX_BRIGHTNESS..=Cleanup::MAX_BRIGHTNESS,
        ));
        ui.label(theme::muted("Contrast"));
        ui.add(egui::Slider::new(
            &mut cleanup.contrast,
            -Cleanup::MAX_CONTRAST..=Cleanup::MAX_CONTRAST,
        ));
        ui.separator();
        for (setting, label) in [
            (&mut cleanup.white_balance, "White balance"),
            (&mut cleanup.auto_orient, "Orient printed pages"),
            (&mut cleanup.deskew, "Straighten text"),
            (&mut cleanup.trim, "Trim margins"),
            (&mut cleanup.sharpen, "Sharpen"),
            (&mut cleanup.mirror, "Flip horizontally"),
            (&mut cleanup.flip, "Flip vertically"),
            (&mut cleanup.skip_blank, "Remove blank pages"),
        ] {
            ui.checkbox(setting, label);
        }
        color::controls(ui, cleanup);
        if ui.add(theme::quiet("Reset adjustments")).clicked() {
            *cleanup = Cleanup::default();
        }
        let enabled = w.document.page().is_some() && *cleanup != Cleanup::default();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(enabled, theme::button("Apply selection"))
                .clicked()
            {
                w.adjust(ui.ctx(), false);
            }
            if ui.add_enabled(enabled, theme::quiet("Apply all")).clicked() {
                w.adjust(ui.ctx(), true);
            }
        });
        ui.label(theme::muted(
            "New scans use these settings. Undo restores the original pages.",
        ));
    });
}

pub(super) fn profiles(w: &mut Workspace, ui: &mut egui::Ui) {
    if !w.preferences.visible {
        return;
    }
    let close = super::auxiliary(ui, "Profiles and devices", [560., 456.], |ui| {
        let editable = !w.scanner_busy() && w.scanner.series_pages().is_none();
        if !editable {
            ui.label(theme::muted(
                "Finish the current operation to change settings.",
            ));
        }
        ui.add_enabled_ui(editable, |ui| {
            egui::ScrollArea::vertical()
                .max_height((ui.ctx().viewport_rect().height() - 108.).max(160.))
                .show(ui, |ui| {
                    let names = w
                        .preferences
                        .store
                        .profiles
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>();
                    ui.horizontal_wrapped(|ui| {
                        for name in names {
                            let active = w.preferences.store.active.as_ref() == Some(&name);
                            if ui.selectable_label(active, &name).clicked() && !w.scanner_busy() {
                                w.apply_profile(&name, ui.ctx());
                            }
                        }
                    });
                    ui.label(theme::muted(
                        "Save the current source, crop areas, adjustments and output settings.",
                    ));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut w.preferences.name)
                                .hint_text("Profile name")
                                .desired_width(218.),
                        );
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
                        if exists && ui.add(theme::quiet("Delete")).clicked() {
                            let mut store = w.preferences.store.clone();
                            store.profiles.remove(&name);
                            if store.active.as_ref() == Some(&name) {
                                store.active = None;
                            }
                            if w.persist(store) {
                                w.preferences.name.clear();
                            }
                        }
                    });
                    ui.separator();
                    ui.label(RichText::new("Automatic output").strong());
                    let mut browse = false;
                    let plan = &mut w.scanner.options.output;
                    ui.checkbox(
                        &mut plan.automatic,
                        "Save after a scan or at the end of a series",
                    );
                    ui.horizontal(|ui| {
                        let choose = ui
                            .add(theme::quiet("Choose folder"))
                            .on_hover_text("Choose an output folder (Alt+O)");
                        browse = choose.clicked()
                            || (editable
                                && ui.input_mut(|i| {
                                    i.consume_key(egui::Modifiers::ALT, egui::Key::O)
                                }));
                        let label = if plan.directory.as_os_str().is_empty() {
                            "No folder selected".into()
                        } else {
                            plan.directory.display().to_string()
                        };
                        ui.add(egui::Label::new(theme::muted(label)).truncate());
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut plan.template)
                            .desired_width(f32::INFINITY)
                            .hint_text("Filename"),
                    );
                    ui.small("{date}   {counter}   {group}   {pages}   {title}   {suggested}");
                    egui::CollapsingHeader::new("Folders and batch formats").show(ui,|ui|{
                        ui.label(theme::muted("Use / for a subfolder, as in {type}/{doc_date} {sender} {counter:03}"));
                        ui.label(theme::muted("Other fields include {time}, {year}, {month}, {day}, {page}, {profile} and {scanner}."));
                        let batch=&mut w.scanner.options.batch;
                        ui.checkbox(&mut batch.per_group,"Separate document for each group");
                        ui.horizontal(|ui|{
                            ui.label("Pages per file");
                            ui.add(egui::DragValue::new(&mut batch.max_pages).range(0..=99999));
                            ui.label(theme::muted("0 for unlimited"));
                        });
                        ui.label(theme::muted("Also save"));
                        ui.horizontal_wrapped(|ui|{
                            for format in scanna::ExportFormat::ALL {
                                if format.extension() == w.export_format.extension(){continue;}
                                let mut selected=batch.copies.contains(&format);
                                if ui.toggle_value(&mut selected,format.label()).changed() {
                                    batch.copies.retain(|f| f.extension()!=format.extension());
                                    if selected {batch.copies.push(format);}
                                }
                            }
                        });
                    });
                    egui::CollapsingHeader::new("Text recognition and JPEG quality")
                        .show(ui, |ui| encoding(ui, &mut w.scanner.options.export));
                    if !plan.valid() {
                        ui.colored_label(theme::palette(ui.ctx()).error, "Choose a folder and a valid filename.");
                    }
                    ui.separator();
                    naming::settings(w, ui);
                    let program = &mut w.scanner.options.export.after_save;
                    let select = egui::CollapsingHeader::new("After saving")
                        .default_open(program.is_some())
                        .show(ui, |ui| {
                            ui.label(theme::muted("A trusted program receives each saved file as its only argument."));
                            if let Some(path) = program.as_ref() {
                                ui.add(egui::Label::new(path.display().to_string()).truncate())
                                    .on_hover_text(path.display().to_string());
                            }
                            ui.horizontal(|ui| {
                                let select = ui.add(theme::quiet("Choose program…")).on_hover_text("Choose program (Alt+P)").clicked();
                                if program.is_some() && ui.add(theme::quiet("Disable")).clicked() {
                                    *program = None;
                                }
                                select
                            }).inner
                        }).body_returned.unwrap_or(false);
                    if select || (editable && ui.input_mut(|i|i.consume_key(egui::Modifiers::ALT,egui::Key::P))) {
                        w.open_files(super::FileMode::Program,ui.ctx());
                    }
                    if browse {
                        w.open_files(super::FileMode::Folder, ui.ctx());
                    }
                    ui.label(RichText::new("AirScan").strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut w.preferences.address)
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
                });
        });
        if !w.preferences.message.is_empty() {
            ui.label(theme::muted(&w.preferences.message));
        }
    });
    if close {
        w.preferences.visible = false;
    }
}

pub(super) fn dialogs(w: &mut Workspace, ui: &mut egui::Ui) {
    profiles(w, ui);
    if w.edits.group_dialog {
        let close = super::auxiliary(ui, "Group pages", [410., 190.], |ui| {
            let enabled = w.worker.is_none() && w.document.page().is_some();
            let count = w.indices().len();
            ui.label(if count == 1 {
                "1 page selected".to_owned()
            } else {
                format!("{count} pages selected")
            });
            let field = ui.add(
                egui::TextEdit::singleline(&mut w.edits.group)
                    .hint_text("Group name")
                    .desired_width(f32::INFINITY),
            );
            if ui.ctx().memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let submit = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let name = w.edits.group.trim().to_owned();
            ui.horizontal(|ui| {
                if (ui
                    .add_enabled(enabled && !name.is_empty(), theme::primary(ui, "Group"))
                    .clicked()
                    || submit)
                    && enabled
                    && !name.is_empty()
                {
                    w.group_pages(&name);
                    w.edits.group_dialog = false;
                }
                if ui.add(theme::quiet("Cancel")).clicked() {
                    w.edits.group_dialog = false;
                }
            });
        });
        if close {
            w.edits.group_dialog = false;
        }
    }
    if let Some(text) = &mut w.edits.text {
        let close = super::auxiliary(ui, "Recognized text", [580., 460.], |ui| {
            if text.trim().is_empty() {
                ui.label("No printed Latin text detected.");
            }
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - 56.).max(60.))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .desired_width(f32::INFINITY)
                            .desired_rows(9),
                    );
                });
            ui.horizontal(|ui| {
                if ui.add(theme::primary(ui, "Copy text")).clicked() {
                    ui.ctx().copy_text(text.clone());
                }
            });
        });
        if close {
            w.edits.text = None;
        }
    }
}

fn encoding(ui: &mut egui::Ui, settings: &mut scanna::ExportSettings) {
    use scanna::OcrProvider;

    let reader = &mut settings.recognition;
    ui.horizontal_wrapped(|ui| {
        ui.label("Reader");
        ui.selectable_value(&mut reader.provider, OcrProvider::Bundled, "Bundled");
        ui.selectable_value(&mut reader.provider, OcrProvider::Automatic, "Automatic");
        ui.add_enabled_ui(cfg!(any(windows, target_os = "macos")), |ui| {
            ui.selectable_value(&mut reader.provider, OcrProvider::System, "System only");
        });
    });
    let help = match reader.provider {
        OcrProvider::Bundled => "Offline models work best with printed English.",
        OcrProvider::Automatic => "Try the system reader first, then use the bundled models.",
        OcrProvider::System => "Stop if the system reader or language is unavailable.",
    };
    ui.label(theme::muted(help));
    if reader.provider != OcrProvider::Bundled {
        ui.horizontal(|ui| {
            ui.label("Language");
            ui.add(
                egui::TextEdit::singleline(&mut reader.language)
                    .desired_width(140.)
                    .hint_text("System default"),
            );
            if reader.valid() {
                ui.label(theme::muted("e.g. fr-FR"));
            } else {
                ui.colored_label(theme::palette(ui.ctx()).error, "Use a tag like fr-FR.");
            }
        });
    }
    let mut compress = settings.jpeg_quality.is_some();
    if ui
        .checkbox(&mut compress, "Recompress JPEG and PDF images")
        .changed()
    {
        settings.jpeg_quality = compress.then_some(94);
    }
    if let Some(value) = &mut settings.jpeg_quality {
        ui.add(egui::Slider::new(value, 1..=100).text("Quality"));
    } else {
        ui.label(theme::muted("Keep original JPEG data when possible."));
    }
}
