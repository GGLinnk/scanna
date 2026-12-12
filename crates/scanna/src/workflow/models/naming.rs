use super::{ModelError, ModelInput, ModelServer, ModelService, defaults};
use crate::workflow::Suggestion;
use base64::prelude::*;
use image::{DynamicImage, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};

fn filing_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string"},
            "sender": {"type": "string"},
            "type": {"type": "string"},
            "date": {"type": "string"}
        },
        "required": ["title", "sender", "type", "date"],
        "additionalProperties": false
    })
}

/// Optional local inference settings saved with a scan profile.
#[derive(Default, Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NamingModel {
    /// Service chosen by the user.
    pub server: ModelServer,
    /// Installed model identifier.
    pub model: String,
    /// Data allowed in the local request.
    pub input: ModelInput,
}

impl NamingModel {
    /// Checks the model and port without contacting a server.
    pub fn valid(&self) -> bool {
        self.server.port != 0
            && !self.model.trim().is_empty()
            && !self.model.chars().any(char::is_control)
    }

    /// Requests structured metadata from a local server.
    ///
    /// The caller supplies only the edited, visible first page.
    /// Input settings gate the text and image independently.
    ///
    /// # Errors
    ///
    /// Invalid settings, missing images, protocol errors and malformed metadata stop the operation.
    pub fn suggest(
        &self,
        text: &str,
        page: Option<&DynamicImage>,
    ) -> Result<Suggestion, ModelError> {
        if !self.valid() {
            return Err(ModelError::Settings);
        }
        let text = if self.input.uses_text() {
            &text[..text.floor_char_boundary(defaults::MAX_OCR_BYTES)]
        } else {
            ""
        };
        let image = if self.input.uses_image() {
            let frame = page
                .ok_or(ModelError::Settings)?
                .thumbnail(defaults::IMAGE_EDGE, defaults::IMAGE_EDGE);
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, defaults::QUALITY)
                .encode_image(&crate::document::processing::flatten(frame))?;
            Some(BASE64_STANDARD.encode(jpeg))
        } else {
            None
        };
        let prompt = format!("Document text\n{text}");
        let result = if self.server.service == ModelService::Ollama {
            let mut user = json!({"role":"user","content":prompt});
            if let Some(image) = image {
                user["images"] = json!([image]);
            }
            let reply = self.server.request(
                "api/chat",
                Some(json!({
                    "model": self.model,
                    "stream": false,
                    "think": false,
                    "options": {"temperature": 0},
                    "format": filing_schema(),
                    "messages": [{"role":"system","content":defaults::INSTRUCTIONS}, user]
                })),
            )?;
            reply["message"]["content"].as_str().map(str::to_owned)
        } else {
            let content = match image {
                Some(data) => json!([
                    {"type":"text","text":prompt},
                    {"type":"image_url","image_url":{"url":format!("data:image/jpeg;base64,{data}")}}
                ]),
                None => Value::String(prompt),
            };
            let reply = self.server.request(
                "v1/chat/completions",
                Some(json!({
                    "model": self.model,
                    "stream": false,
                    "temperature": 0,
                    "response_format": {
                        "type": "json_schema",
                        "json_schema": {
                            "name": "scanna_filing",
                            "strict": true,
                            "schema": filing_schema()
                        }
                    },
                    "messages": [
                        {"role": "system", "content": defaults::INSTRUCTIONS},
                        {"role": "user", "content": content}
                    ]
                })),
            )?;
            reply["choices"][0]["message"]["content"].as_str().map(str::to_owned)
        }.ok_or(ModelError::Response)?;
        let fields: Value = serde_json::from_str(result.trim())?;
        let mut suggestion = Suggestion::from_text(text);
        let mut found = false;
        for (key, destination) in [
            ("title", &mut suggestion.title),
            ("sender", &mut suggestion.sender),
            ("type", &mut suggestion.kind),
        ] {
            if let Some(value) = fields[key]
                .as_str()
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                *destination = value.to_owned();
                found = true;
            }
        }
        if let Some(date) = fields["date"]
            .as_str()
            .and_then(|s| Suggestion::from_text(s).date)
        {
            suggestion.date = Some(date);
            found = true;
        }
        found.then_some(suggestion).ok_or(ModelError::Response)
    }
}
