/// Capabilities as reported by a model server.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ModelInfo {
    /// Identifier accepted by the server.
    pub id: String,
    /// Whether this model is in memory, if reported.
    pub loaded: Option<bool>,
    /// Whether a page image can be submitted, if reported.
    pub vision: Option<bool>,
}
