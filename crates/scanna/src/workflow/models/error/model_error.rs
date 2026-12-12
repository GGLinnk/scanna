/// A local model service could not provide a usable result.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// The model, port or requested media is missing.
    #[error("Choose a local port, model and a supported input")]
    Settings,
    /// The server did not complete the request.
    #[error("Cannot reach the local model server")]
    Connection(#[from] ureq::Error),
    /// The server rejected the request or returned a redirect.
    #[error("Local model request returned HTTP {0}")]
    Status(u16),
    /// A JSON message was malformed.
    #[error("Cannot decode the local model reply")]
    Json(#[from] serde_json::Error),
    /// The reply did not contain usable filing metadata or model descriptions.
    #[error("Unexpected response from the local model server")]
    Response,
    /// The first page could not be encoded for a vision model.
    #[error("Could not encode the visible first page")]
    Image(#[from] image::ImageError),
    /// The open compatibility API defines no portable loading method.
    #[error("Load this model in the server or enable loading on first use")]
    LoadingUnsupported,
}
