//! Local inference stays optional and separate from ordinary filing.

use crate::desktop::{Workspace, theme, worker::Operation};
use eframe::egui;
use scanna::{ModelInput, ModelServer, ModelService, NamingModel};

pub(super) fn settings(w: &mut Workspace, ui: &mut egui::Ui) {
    let mut request = None;
    egui::CollapsingHeader::new("Local naming model").show(ui, |ui| {
        let options = &mut w.scanner.options;
        let mut enabled = options.naming_model.is_some();
        if ui.checkbox(&mut enabled, "Suggest filing fields with a local server").changed() {
            options.naming_model = enabled.then(NamingModel::default);
        }
        let Some(model) = &mut options.naming_model else {
            ui.label(theme::muted("Document fields use built-in rules."));
            return;
        };
        ui.label(theme::muted("Use a trusted local model. Its server receives the selected data from the first page of each group."));
        ui.horizontal_wrapped(|ui| {
            for protocol in [ModelService::Ollama, ModelService::Studio, ModelService::Compatible] {
                if ui.selectable_label(model.server.service == protocol, protocol.label()).clicked()
                    && model.server.service != protocol {
                    model.server = ModelServer::new(protocol);
                    model.model.clear();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("127.0.0.1");
            ui.add(egui::DragValue::new(&mut model.server.port).range(1..=u16::MAX).prefix("Port "));
            if ui.add_enabled(w.worker.is_none(),theme::quiet("List models")).clicked() {
                request = Some(Operation::ListModels(model.server, None));
            }
            if model.server.service != ModelService::Compatible && ui.add_enabled(
                w.worker.is_none() && model.valid(), theme::quiet("Load selected")).clicked() {
                request = Some(Operation::ListModels(model.server, Some(model.model.clone())));
            }
        });
        ui.add(egui::TextEdit::singleline(&mut model.model).hint_text("Model identifier").desired_width(f32::INFINITY));
        let mut supports_images = None;
        if let Some((server, entries)) = &w.preferences.models && *server == model.server {
            egui::ScrollArea::vertical().id_salt("local-models").max_height(122.).show(ui, |ui| {
                for entry in entries {
                    let state = match entry.loaded {
                        Some(true) => "Loaded",
                        Some(false) => "Idle",
                        None => "Unknown state",
                    };
                    let input = match entry.vision {
                        Some(true) => "Text + image",
                        Some(false) => "Text",
                        None => "Unknown input",
                    };
                    let label = format!("{}   ·   {state}   ·   {input}", entry.id);
                    if ui.selectable_label(entry.id == model.model,label).clicked() {
                        model.model.clone_from(&entry.id);
                    }
                    if entry.id == model.model { supports_images = entry.vision; }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Send");
            ui.selectable_value(&mut model.input, ModelInput::Text, "Text");
            ui.add_enabled_ui(supports_images != Some(false), |ui| {
                ui.selectable_value(&mut model.input, ModelInput::Image, "Image");
                ui.selectable_value(&mut model.input, ModelInput::Both, "Both");
            });
        });
        if supports_images == Some(false) && model.input.uses_image() {
            ui.colored_label(theme::palette(ui.ctx()).error,"Choose text for this model.");
        }
        if !options.output.uses_document_fields() {
            ui.label(theme::muted("Add {suggested} or another document field to the template to use this model."));
        }
    });
    if let Some(operation) = request {
        w.start(operation, ui.ctx());
    }
}
