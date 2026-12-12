/// Which first-page data the chosen local model may receive.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModelInput {
    /// Only the recognized text.
    #[default]
    Text,
    /// Only a reduced rendering with edits applied.
    Image,
    /// Recognized text and the visible image.
    Both,
}

impl ModelInput {
    /// Whether to run recognition for the naming request.
    pub fn uses_text(self) -> bool {
        self != Self::Image
    }

    /// Whether to render the first page for the naming request.
    pub fn uses_image(self) -> bool {
        self != Self::Text
    }
}
