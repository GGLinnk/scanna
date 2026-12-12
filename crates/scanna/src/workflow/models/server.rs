use super::{ModelError, ModelInfo, ModelService, defaults};
use serde_json::{Value, json};

/// Loopback service address without credentials or network hostnames.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelServer {
    /// Local server implementation.
    pub service: ModelService,
    /// TCP port on the IPv4 loopback interface.
    pub port: u16,
}

impl Default for ModelServer {
    fn default() -> Self {
        Self::new(ModelService::default())
    }
}

impl ModelServer {
    /// Selects the conventional local port.
    pub fn new(service: ModelService) -> Self {
        Self {
            service,
            port: service.port(),
        }
    }

    /// Lists available models without submitting any document data.
    ///
    /// # Errors
    ///
    /// Returns an error if the service or its model list cannot be read.
    pub fn models(self) -> Result<Vec<ModelInfo>, ModelError> {
        let (endpoint, list, key) = match self.service {
            ModelService::Ollama => ("api/tags", "models", "name"),
            ModelService::Studio => ("api/v1/models", "models", "key"),
            ModelService::Compatible => ("v1/models", "data", "id"),
        };
        let response = self.request(endpoint, None)?;
        let rows = response[list].as_array().ok_or(ModelError::Response)?;
        let running = (self.service == ModelService::Ollama)
            .then(|| self.request("api/ps", None).ok())
            .flatten();
        let mut models = Vec::new();
        for row in rows {
            if self.service == ModelService::Studio
                && row["type"].as_str().is_some_and(|kind| kind != "llm")
            {
                continue;
            }
            let Some(id) = row[key].as_str().filter(|name| !name.trim().is_empty()) else {
                continue;
            };
            let (loaded, vision) = match self.service {
                ModelService::Ollama => {
                    let loaded =
                        running
                            .as_ref()
                            .and_then(|v| v["models"].as_array())
                            .map(|items| {
                                items
                                    .iter()
                                    .any(|item| item["name"] == id || item["model"] == id)
                            });
                    let details = self.request("api/show", Some(json!({"model":id}))).ok();
                    let vision = details
                        .as_ref()
                        .and_then(|v| v["capabilities"].as_array())
                        .map(|caps| caps.iter().any(|cap| cap == "vision"));
                    (loaded, vision)
                }
                ModelService::Studio => (
                    row["loaded_instances"]
                        .as_array()
                        .map(|items| !items.is_empty()),
                    row["capabilities"]["vision"].as_bool(),
                ),
                ModelService::Compatible => (
                    row["loaded"].as_bool(),
                    row["capabilities"]["vision"].as_bool(),
                ),
            };
            models.push(ModelInfo {
                id: id.into(),
                loaded,
                vision,
            });
        }
        Ok(models)
    }

    /// Asks the local server to load an installed model without sending a page.
    ///
    /// # Errors
    ///
    /// Empty identifiers, unsupported protocols and unsuccessful server requests are reported.
    pub fn load(self, identifier: &str) -> Result<(), ModelError> {
        if identifier.trim().is_empty() {
            return Err(ModelError::Settings);
        }
        match self.service {
            ModelService::Ollama => self.request(
                "api/generate",
                Some(json!({"model":identifier,"stream":false})),
            )?,
            ModelService::Studio => {
                self.request("api/v1/models/load", Some(json!({"model":identifier})))?
            }
            ModelService::Compatible => return Err(ModelError::LoadingUnsupported),
        };
        Ok(())
    }

    pub(super) fn request(self, endpoint: &str, body: Option<Value>) -> Result<Value, ModelError> {
        if self.port == 0 {
            return Err(ModelError::Settings);
        }
        let url = format!("http://127.0.0.1:{}/{endpoint}", self.port);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(defaults::CONNECT))
            .timeout_global(Some(defaults::TIMEOUT))
            .build()
            .into();
        let mut body = body;
        loop {
            let mut reply = match &body {
                Some(data) => agent
                    .post(&url)
                    .header("Content-Type", "application/json")
                    .send(serde_json::to_vec(data)?)?,
                None => agent.get(&url).call()?,
            };
            if !reply.status().is_success() {
                let code = reply.status().as_u16();
                if endpoint == "v1/chat/completions"
                    && matches!(code, 400 | 422)
                    && let Some(Value::Object(fields)) = &mut body
                    && fields.contains_key("response_format")
                    && let Ok(bytes) = reply
                        .body_mut()
                        .with_config()
                        .limit(defaults::MAX_REPLY)
                        .read_to_vec()
                    && unsupported_format(&bytes)
                {
                    // Older local servers may accept only the original chat payload.
                    fields.remove("response_format");
                    fields.remove("temperature");
                    continue;
                }
                return Err(ModelError::Status(code));
            }
            let bytes = reply
                .body_mut()
                .with_config()
                .limit(defaults::MAX_REPLY)
                .read_to_vec()?;
            let data: Value = serde_json::from_slice(&bytes)?;
            if !data["error"].is_null() {
                return Err(ModelError::Response);
            }
            return Ok(data);
        }
    }
}

fn unsupported_format(bytes: &[u8]) -> bool {
    let Ok(data) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    let error = &data["error"];
    let message = error["message"]
        .as_str()
        .or_else(|| error.as_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = error["param"] == "response_format"
        || message.contains("response_format")
        || message.contains("json_schema");
    format
        && (error["code"] == "unsupported_parameter"
            || [
                "unsupported",
                "not supported",
                "does not support",
                "unknown parameter",
                "unrecognized",
            ]
            .iter()
            .any(|phrase| message.contains(phrase)))
}
