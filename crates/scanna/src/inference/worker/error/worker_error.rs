/// A failure in a local model process or its data exchange.
#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    /// An executable was missing or a second registration was attempted.
    #[error("Register one trusted Scanna executable using its absolute path")]
    Executable,
    /// The child process did not finish normally.
    #[error("The model worker exited without a result")]
    Stopped,
    /// The child process exceeded its execution deadline.
    #[error("The model worker timed out")]
    Timeout,
    /// A temporary file or process operation failed.
    #[error("Could not exchange data with the model worker")]
    Io(#[from] std::io::Error),
    /// The worker received or returned an invalid message.
    #[error("Invalid model worker message")]
    Protocol,
    /// The visible image could not be encoded or decoded.
    #[error("Invalid model input image")]
    Image(#[from] image::ImageError),
    /// A request, page or result exceeded the local transfer limits.
    #[error("The model request or result is too large")]
    Limit,
    /// The child rejected the supplied model or its inputs.
    #[error("Model worker failed: {0}")]
    Model(String),
}
