use super::defaults;

/// Protocol used on the local loopback interface.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModelService {
    /// Native Ollama requests for listing, loading and generation.
    #[default]
    Ollama,
    /// LM Studio v1 model management and compatible chat requests.
    Studio,
    /// A server exposing the OpenAI-compatible models and chat endpoints.
    Compatible,
}

impl ModelService {
    /// Returns the conventional local port for this service.
    pub fn port(self) -> u16 {
        match self {
            Self::Ollama => defaults::OLLAMA_PORT,
            Self::Studio => defaults::STUDIO_PORT,
            Self::Compatible => defaults::COMPATIBLE_PORT,
        }
    }

    /// Returns the name displayed in scanner profiles.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::Studio => "LM Studio",
            Self::Compatible => "Compatible",
        }
    }
}
