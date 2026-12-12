/// Errors from preparing and validating a native Windows package.
#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    /// The caller did not supply a signing subject.
    #[error("Supply a valid certificate subject such as CN=Example")]
    Publisher,
    /// Scanna needs a console or desktop executable in its payload.
    #[error("Include a Scanna executable in the package")]
    MissingExecutable,
    /// Windows has no supported package target for this architecture.
    #[error("Unsupported Windows package architecture {0}")]
    Architecture(&'static str),
    /// A payload file is outside the Scanna distribution.
    #[error("Unexpected package entry {0}")]
    UnexpectedEntry(String),
    /// The named payload is not a readable Windows binary.
    #[error("Could not read the Windows executable {0}")]
    InvalidBinary(String, #[source] object::read::Error),
    /// The supplied binary targets another architecture or subsystem.
    #[error("Check the architecture and Windows subsystem of {0}. Use release builds")]
    Payload(String),
    /// A Windows memory stream could not hold the file.
    #[error("The package entry exceeds the Windows memory stream limit")]
    StreamSize,
    /// Windows could not create or validate the package.
    #[error("Windows could not build or verify the MSIX package")]
    Windows(#[from] windows::core::Error),
    /// Windows could not allocate a stream for the package.
    #[error("Windows could not allocate a package stream")]
    Memory,
    /// A required package logo could not be encoded.
    #[error("Could not encode the Scanna logo")]
    Logo(#[from] png::EncodingError),
}
