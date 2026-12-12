//! Choose one local reader and keep the profile's language editable across machines.

use super::{FileMode, Operation, Workspace, defaults::*, quality, theme};
use crate::desktop::workspace::Languages;
use eframe::egui::{self, Key, Modifiers, Ui};
use scanna::{OcrProvider, Recognition, SystemOcr};

fn shortcut(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !crate::desktop::layout::popup_open(ui.ctx())
        && ui.input_mut(|input| input.consume_key(Modifiers::ALT, key))
}

fn name(provider: OcrProvider) -> &'static str {
    match provider {
        OcrProvider::Bundled => "Bundled",
        OcrProvider::Automatic => "Automatic",
        OcrProvider::System => "System only",
        OcrProvider::Block => "5×7 capitals",
        OcrProvider::Pack => "Installed pair",
        OcrProvider::Tesseract => "Tesseract",
    }
}

fn option(ui: &Ui, current: OcrProvider, provider: OcrProvider) -> egui::Button<'static> {
    let (label, key) = match provider {
        OcrProvider::Bundled => (name(provider), Some(Key::B)),
        OcrProvider::Automatic => (name(provider), Some(Key::A)),
        OcrProvider::Tesseract => ("Choose Tesseract…", Some(Key::T)),
        OcrProvider::Pack => (name(provider), Some(Key::I)),
        _ => (name(provider), None),
    };
    let entry = egui::Button::selectable(current == provider, label)
        .min_size(egui::vec2(ui.available_width(), theme::CONTROL_HEIGHT));
    if let Some(key) = key {
        let shortcut = egui::KeyboardShortcut::new(Modifiers::ALT, key);
        entry.shortcut_text(ui.ctx().format_shortcut(&shortcut))
    } else {
        entry
    }
}

fn label(ui: &mut Ui, title: &str) -> egui::Id {
    let width = theme::label_width(ui, "Language") + theme::SECTION_SPACE;
    ui.allocate_ui_with_layout(
        egui::vec2(width, theme::CONTROL_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.label(title).id
        },
    )
    .inner
}

fn feedback(ui: &mut Ui, reader: &Recognition, catalog: &Languages) {
    if !reader.valid() {
        let message = if reader.provider == OcrProvider::Tesseract {
            "Check the executable and use codes such as fra+eng."
        } else {
            "Use a language tag such as fr-FR."
        };
        ui.colored_label(theme::palette(ui.ctx()).error, message);
        return;
    }
    let automatic = reader.provider == OcrProvider::Automatic;
    let cause = match catalog {
        Languages::Idle | Languages::Loading(_) => {
            ui.label(theme::muted("Checking system languages…"));
            return;
        }
        Languages::Failed(error) => {
            ui.colored_label(theme::palette(ui.ctx()).error, error);
            return;
        }
        Languages::Ready(SystemOcr::ManualLanguage) => {
            ui.label(theme::muted(
                "Enter a language tag or leave it blank for the system default.",
            ));
            return;
        }
        Languages::Ready(SystemOcr::PackageRequired) => "Windows OCR requires a packaged app.",
        Languages::Ready(SystemOcr::Unsupported) => "No system reader on this platform.",
        Languages::Ready(SystemOcr::Available { languages }) if languages.is_empty() => {
            "No system languages installed."
        }
        Languages::Ready(SystemOcr::Available { languages })
            if !reader.language.is_empty()
                && !languages
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case(&reader.language)) =>
        {
            "This tag is not in the system list."
        }
        Languages::Ready(SystemOcr::Available { .. }) => {
            ui.label(theme::muted(if automatic {
                "Try the system reader first, then use Bundled if needed."
            } else {
                "Stop if the system cannot read this language."
            }));
            return;
        }
    };
    let choices = matches!(catalog, Languages::Ready(SystemOcr::Available { languages }) if !languages.is_empty());
    if automatic {
        let fallback = if choices {
            "Bundled is the fallback."
        } else {
            "Automatic uses Bundled here."
        };
        ui.label(theme::muted(format!("{cause} {fallback}")));
    } else {
        let recovery = if choices {
            "Choose a listed language or use Bundled."
        } else {
            "Use Bundled or Automatic."
        };
        ui.colored_label(
            theme::palette(ui.ctx()).error,
            format!("{cause} {recovery}"),
        );
    }
}

fn language(ui: &mut Ui, reader: &mut Recognition, catalog: &mut Languages) {
    let external = reader.provider == OcrProvider::Tesseract;
    if !external {
        catalog.refresh(ui.ctx());
    }
    let focus = shortcut(ui, Key::L);
    theme::action_row(ui, |ui| {
        let title = label(ui, "Language");
        let field = ui
            .add(
                theme::field(&mut reader.language)
                    .id_salt("reader-language")
                    .desired_width(LANGUAGE_WIDTH)
                    .hint_text(if external {
                        "Default"
                    } else {
                        "System default"
                    }),
            )
            .labelled_by(title)
            .on_hover_text("Edit the language (Alt+L)");
        if focus {
            field.request_focus();
            field.scroll_to_me(None);
        }
        if external {
            ui.label(theme::muted("e.g. fra+eng"));
        } else if let Languages::Ready(SystemOcr::Available { languages }) = catalog
            && !languages.is_empty()
        {
            egui::ComboBox::from_id_salt("reader-choices")
                .width(CHOICES_WIDTH)
                .selected_text("Use language…")
                .show_ui(ui, |ui| {
                    theme::menu_list(ui);
                    if ui
                        .selectable_label(reader.language.is_empty(), "System default")
                        .clicked()
                    {
                        reader.language.clear();
                    }
                    for tag in languages {
                        if ui
                            .selectable_label(
                                tag.eq_ignore_ascii_case(&reader.language),
                                tag.as_str(),
                            )
                            .clicked()
                        {
                            reader.language.clone_from(tag);
                        }
                    }
                })
                .response
                .labelled_by(title)
                .on_hover_text("Select a language reported by this system");
        }
    });
    if external && reader.valid() {
        ui.label(theme::muted(
            "The selected program reads the visible image locally.",
        ));
    } else {
        feedback(ui, reader, catalog);
    }
}

pub(super) fn show(w: &mut Workspace, ui: &mut Ui, focus_reader: bool) {
    let settings = &mut w.scanner.options.export;
    let reader = &mut settings.recognition;
    let previous = reader.provider;
    let mut use_pack = shortcut(ui, Key::I);
    let mut choose = false;
    if shortcut(ui, Key::A) {
        reader.provider = OcrProvider::Automatic;
    } else if shortcut(ui, Key::B) {
        reader.provider = OcrProvider::Bundled;
    }
    theme::action_row(ui, |ui| {
        let title = label(ui, "Reader");
        let picker = egui::ComboBox::from_id_salt("reader-provider")
            .width(READER_WIDTH)
            .height(
                READER_ROWS * (theme::CONTROL_HEIGHT + theme::ITEM_SPACE) + theme::SECTION_SPACE,
            )
            .selected_text(name(reader.provider))
            .show_ui(ui, |ui| {
                theme::menu_list(ui);
                for candidate in [
                    OcrProvider::Bundled,
                    OcrProvider::Automatic,
                    OcrProvider::System,
                    OcrProvider::Block,
                ] {
                    let available =
                        candidate != OcrProvider::System || cfg!(any(windows, target_os = "macos"));
                    let hint = match candidate {
                        OcrProvider::Automatic => "Try the system reader first (Alt+A)",
                        OcrProvider::Bundled => "Use offline English models (Alt+B)",
                        OcrProvider::System if !available => "Available on Windows and macOS",
                        OcrProvider::System => "Require a system reader and the chosen language",
                        _ => "Read separated 5×7 capitals and digits",
                    };
                    let entry = ui.add_enabled(available, option(ui, reader.provider, candidate));
                    if entry
                        .on_hover_text(hint)
                        .on_disabled_hover_text(hint)
                        .clicked()
                    {
                        reader.provider = candidate;
                    }
                }
                theme::separate_sections(ui);
                use_pack |= ui
                    .add(option(ui, reader.provider, OcrProvider::Pack))
                    .on_hover_text("Check and use the latest installed models (Alt+I)")
                    .clicked();
                choose = ui
                    .add(option(ui, reader.provider, OcrProvider::Tesseract))
                    .on_hover_text("Use an installed executable (Alt+T)")
                    .clicked();
            })
            .response
            .labelled_by(title)
            .on_hover_text("Choose the reader (Alt+R)");
        if focus_reader {
            picker.request_focus();
            picker.scroll_to_me(None);
        }
    });
    if previous != reader.provider
        && (matches!(reader.provider, OcrProvider::Block | OcrProvider::Bundled)
            || matches!(previous, OcrProvider::Pack | OcrProvider::Tesseract))
    {
        reader.language.clear();
    }
    let help = match reader.provider {
        OcrProvider::Bundled => Some("Offline models work best with printed English."),
        OcrProvider::Block => Some("Read separated 5×7 capitals and digits on a light background."),
        OcrProvider::Pack => Some("Scanna verifies both local models before use."),
        OcrProvider::Tesseract | OcrProvider::Automatic | OcrProvider::System => None,
    };
    if let Some(help) = help {
        ui.label(theme::muted(help));
    } else {
        language(ui, reader, &mut w.preferences.languages);
    }
    if reader.provider == OcrProvider::Tesseract {
        theme::action_row(ui, |ui| {
            choose |= ui
                .add(theme::quiet("Change Tesseract…"))
                .on_hover_text("Use another installed executable (Alt+T)")
                .clicked();
            let path = reader.tesseract.display().to_string();
            ui.add(egui::Label::new(theme::muted(&path)).truncate())
                .on_hover_text(path);
        });
    }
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
