/// Driverless discovery, device protocol and transfer failures.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    /// The service URL cannot be parsed.
    #[error("Invalid AirScan URL")]
    Url(#[from] url::ParseError),
    /// The endpoint violates the supported URL constraints.
    #[error("Use an HTTP or HTTPS scanner endpoint without credentials, query or fragment")]
    Endpoint,
    /// The optional private authority file or its origin mapping is invalid.
    #[error("Check SCANNA_AIRSCAN_TRUST and its HTTPS origins and local PEM files")]
    Trust,
    /// The configured root certificate has changed.
    #[error("The AirScan authority does not match the configured SHA-256 fingerprint")]
    Fingerprint,
    /// DNS service discovery failed.
    #[error("Local AirScan discovery failed")]
    Discovery(#[from] mdns_sd::Error),
    /// The HTTP transport failed.
    #[error("AirScan request failed")]
    Request(#[from] Box<ureq::Error>),
    /// The scanner could not provide the next page within the polling deadline.
    #[error("The scanner could not provide the next page in time")]
    ReadyTimeout,
    /// The cancellation worker could not start or shut down correctly.
    #[error("Could not supervise the AirScan job")]
    Supervision,
    /// The device returned an unexpected HTTP status code.
    #[error("AirScan returned HTTP {0}")]
    Status(u16),
    /// The capabilities XML is malformed.
    #[error("Invalid scanner capabilities")]
    Xml(#[from] roxmltree::Error),
    /// The device advertised no usable input and image format pair.
    #[error("The scanner did not advertise a compatible input and raster format")]
    Capabilities,
    /// The job location is missing or outside the device origin.
    #[error("The scanner returned a missing or unexpected job address")]
    Job,
    /// The transferred image could not be decoded.
    #[error("Could not decode the scanned image")]
    Decode(#[from] image::ImageError),
    /// The decoded page could not be staged locally.
    #[error("Could not store the scanned page")]
    Page(#[from] crate::DocumentError),
}
impl From<ureq::Error> for NetworkError {
    fn from(error: ureq::Error) -> Self {
        Self::Request(Box::new(error))
    }
}
