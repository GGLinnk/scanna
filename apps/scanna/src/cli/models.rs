use clap::{Args, ValueEnum};
use scanna::{ModelInput, ModelServer, ModelService, NamingModel, ScanProfile};

#[derive(Args)]
pub(crate) struct ModelOptions {
    /// Ask an installed local model to suggest filing fields for each group.
    #[arg(
        env = "SCANNA_NAME_MODEL",
        hide_env_values = true,
        long,
        requires = "folder"
    )]
    name_model: Option<String>,
    /// Local model protocol.
    #[arg(
        env = "SCANNA_MODEL_SERVICE",
        hide_env_values = true,
        long,
        requires = "name_model"
    )]
    model_service: Option<Service>,
    /// Override the loopback server port.
    #[arg(env = "SCANNA_MODEL_PORT", hide_env_values = true, long, requires = "name_model", value_parser = clap::value_parser!(u16).range(1..))]
    model_port: Option<u16>,
    /// First-page data permitted in a naming request.
    #[arg(
        env = "SCANNA_MODEL_INPUT",
        hide_env_values = true,
        long,
        requires = "name_model"
    )]
    model_input: Option<Input>,
    /// Disable model requests saved in the selected profile.
    #[arg(
        env = "SCANNA_NO_MODEL",
        hide_env_values = true,
        long,
        conflicts_with = "name_model"
    )]
    no_model: bool,
}

#[derive(ValueEnum, Clone, Copy, Default)]
pub(crate) enum Service {
    #[default]
    Ollama,
    Studio,
    Compatible,
}

impl Service {
    pub(super) fn server(self, port: Option<u16>) -> ModelServer {
        let service = match self {
            Self::Ollama => ModelService::Ollama,
            Self::Studio => ModelService::Studio,
            Self::Compatible => ModelService::Compatible,
        };
        ModelServer {
            service,
            port: port.unwrap_or_else(|| service.port()),
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Default)]
enum Input {
    #[default]
    Text,
    Image,
    Both,
}

impl ModelOptions {
    pub(super) fn configure(&self, profile: &mut ScanProfile, explicit_template: bool) {
        if let Some(model) = &self.name_model {
            profile.naming_model = Some(NamingModel {
                model: model.clone(),
                server: self
                    .model_service
                    .unwrap_or_default()
                    .server(self.model_port),
                input: match self.model_input.unwrap_or_default() {
                    Input::Text => ModelInput::Text,
                    Input::Image => ModelInput::Image,
                    Input::Both => ModelInput::Both,
                },
            });
            if !explicit_template && !profile.output.uses_document_fields() {
                profile.output.template = "{suggested} {counter}".into();
            }
        } else if self.no_model {
            profile.naming_model = None;
        }
    }
}
