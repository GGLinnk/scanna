//! Local model selection and results for a single page.

use super::{FileMode, auxiliary, focus};
use crate::desktop::{Workspace, theme, worker::Operation};
use eframe::egui;
use scanna::{
    LocalOcr, Page,
    inference::{ImageInput, ImageModel, Layout, Normalization},
};
use std::path::PathBuf;

const TITLE: &str = "Analyze page";

#[derive(Clone, Copy)]
pub(in crate::desktop) enum ModelFile {
    Image,
    Detector,
    Recognizer,
}

#[derive(Default, Clone)]
pub(in crate::desktop) struct Models {
    model: PathBuf,
    detector: PathBuf,
    recognizer: PathBuf,
    ocr: bool,
    input: ImageInput,
}

#[derive(Default)]
pub(in crate::desktop) struct Analysis {
    visible: bool,
    models: Models,
    pub result: String,
}

impl Models {
    pub(in crate::desktop) fn run(self, page: Page) -> anyhow::Result<String> {
        if self.ocr {
            let engine =
                if self.detector.as_os_str().is_empty() && self.recognizer.as_os_str().is_empty() {
                    LocalOcr::new()?
                } else {
                    LocalOcr::from_files(&self.detector, &self.recognizer)?
                };
            return Ok(serde_json::to_string_pretty(&engine.read(&page)?)?);
        }
        Ok(serde_json::to_string_pretty(&ImageModel::analyze_file(
            &self.model,
            &page,
            &self.input,
            32,
        )?)?)
    }
}

impl Workspace {
    pub(super) fn analyze(&mut self, ctx: &egui::Context) {
        if self.analysis.visible {
            focus(ctx, TITLE);
        }
        self.analysis.visible = true;
    }

    pub(super) fn select_model(&mut self, target: ModelFile, path: PathBuf) {
        let models = &mut self.analysis.models;
        match target {
            ModelFile::Image => models.model = path,
            ModelFile::Detector => models.detector = path,
            ModelFile::Recognizer => models.recognizer = path,
        }
        self.analysis.visible = true;
        self.analysis.result.clear();
    }
}

pub(super) fn draw(w: &mut Workspace, parent: &egui::Ui) {
    if !w.analysis.visible {
        return;
    }
    let mut form = std::mem::take(&mut w.analysis);
    let closed = auxiliary(parent, TITLE, [584., 506.], |ui| {
        let models = &mut form.models;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut models.ocr, false, "ONNX image model");
            ui.selectable_value(&mut models.ocr, true, "Text and coordinates");
        });
        ui.label(theme::muted(
            "Only use trusted models. Scanna runs selected files in a local process.",
        ));
        let mut file = |ui: &mut egui::Ui, title: &str, target: ModelFile, path: &mut PathBuf| {
            ui.horizontal(|ui| {
                let shortcut = matches!(target, ModelFile::Image);
                if ui
                    .add(if shortcut {
                        theme::quiet(theme::cue(ui, title, egui::Key::O))
                    } else {
                        theme::quiet(title)
                    })
                    .on_hover_text(if shortcut {
                        "Open model"
                    } else {
                        "Choose a model file"
                    })
                    .clicked()
                    || (shortcut
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::O)))
                {
                    w.open_files(FileMode::Model(target), ui.ctx());
                }
                if path.as_os_str().is_empty() {
                    ui.label(theme::muted(if models.ocr {
                        "Bundled model"
                    } else {
                        "Choose a local .onnx file"
                    }));
                } else {
                    if ui.small_button("Clear").clicked() {
                        path.clear();
                    }
                    ui.add(
                        egui::Label::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .truncate(),
                    )
                    .on_hover_text(path.display().to_string());
                }
            });
        };
        let ready = if models.ocr {
            file(ui, "Detector…", ModelFile::Detector, &mut models.detector);
            file(
                ui,
                "Recognizer…",
                ModelFile::Recognizer,
                &mut models.recognizer,
            );
            let valid =
                models.detector.as_os_str().is_empty() == models.recognizer.as_os_str().is_empty();
            if !valid {
                ui.label("Choose both models or clear both to use the bundled pair.");
            }
            valid
        } else {
            file(ui, "Choose model…", ModelFile::Image, &mut models.model);
            let input = &mut models.input;
            ui.horizontal_wrapped(|ui| {
                ui.label("Layout");
                ui.selectable_value(&mut input.layout, Layout::Auto, "Auto");
                ui.selectable_value(&mut input.layout, Layout::ChannelsFirst, "NCHW");
                ui.selectable_value(&mut input.layout, Layout::ChannelsLast, "NHWC");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Pixels");
                ui.selectable_value(&mut input.normalization, Normalization::Unit, "0 to 1");
                ui.selectable_value(&mut input.normalization, Normalization::Signed, "-1 to 1");
                ui.selectable_value(&mut input.normalization, Normalization::Raw, "0 to 255");
                ui.selectable_value(
                    &mut input.normalization,
                    Normalization::ImageNet,
                    "ImageNet",
                );
            });
            ui.horizontal_wrapped(|ui| {
                let mut resize = input.size.is_some();
                if ui.checkbox(&mut resize, "Resize dynamic input").changed() {
                    input.size = resize.then_some([224, 224]);
                }
                if let Some([width, height]) = &mut input.size {
                    ui.add(egui::DragValue::new(width).range(1..=8192));
                    ui.label("×");
                    ui.add(egui::DragValue::new(height).range(1..=8192));
                }
            });
            !models.model.as_os_str().is_empty()
        };
        let action = if w
            .document
            .page()
            .is_some_and(|page| !page.areas().0.is_empty())
        {
            "Analyze active area"
        } else {
            "Analyze current page"
        };
        ui.horizontal_wrapped(|ui| {
            let enabled = ready && w.worker.is_none() && w.document.page().is_some();
            let submit = ui
                .add_enabled(enabled, theme::primary(ui, action))
                .on_hover_text("Analyze (Ctrl+Enter)")
                .clicked()
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
            if submit
                && enabled
                && let Some(page) = w.document.page().map(|page| page.active_view().clone())
            {
                form.result.clear();
                w.start(
                    Operation::Analyze(Box::new((models.clone(), page))),
                    ui.ctx(),
                );
            }
            if models.ocr && ready && !models.detector.as_os_str().is_empty() {
                let enabled =
                    !w.scanner_busy() && w.scanner.series_pages().is_none() && w.worker.is_none();
                let install = ui
                    .add_enabled(
                        enabled,
                        theme::quiet(theme::cue(ui, "Install and use pair", egui::Key::I)),
                    )
                    .on_hover_text("Verify these models and use them for capture and export")
                    .clicked()
                    || ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::I));
                if enabled && install {
                    form.result.clear();
                    w.start(
                        Operation::OcrPack {
                            config: w.preferences.config.clone(),
                            install: Some([models.detector.clone(), models.recognizer.clone()]),
                        },
                        ui.ctx(),
                    );
                }
            }
            if !form.result.is_empty() && ui.add(theme::quiet("Copy result")).clicked() {
                ui.ctx().copy_text(form.result.clone());
            }
        });
        theme::separate_sections(ui);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut form.result)
                    .code_editor()
                    .desired_rows(9)
                    .desired_width(f32::INFINITY)
                    .hint_text("Results will appear here."),
            );
        });
    });
    form.visible = !closed;
    w.analysis = form;
}
