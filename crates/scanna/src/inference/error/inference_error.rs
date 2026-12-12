use crate::WorkerError;

/// Model loading, image conversion and execution errors.
#[derive(Debug, thiserror::Error)]
pub enum InferenceError {
    /// An isolated local model worker failed.
    #[error(transparent)]
    Worker(#[from] WorkerError),
    /// An ONNX model could not be loaded.
    #[error("Could not load the image model")]
    Model(#[from] rten::LoadError),
    /// The page could not be rendered.
    #[error("Could not render the input page")]
    Image(#[from] crate::DocumentError),
    /// An input or output name was absent or ambiguous.
    #[error("Choose a model with a single image input and a valid output name")]
    Name,
    /// Model dimensions are invalid or exceed the supported image size.
    #[error("Expected a grayscale or RGB image with three or four axes and at most 16 megapixels")]
    Shape,
    /// The model produces a non-tensor output.
    #[error("Only numeric tensor outputs are supported")]
    Type,
    /// The inference engine could not execute the graph.
    #[error("Image model execution failed")]
    Execution(#[from] rten::RunError),
}
