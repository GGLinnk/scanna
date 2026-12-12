/// Driverless discovery, device protocol and transfer failures.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    #[error("Invalid AirScan URL")]
    Url(#[from] url::ParseError),
    #[error("Use an HTTP or HTTPS scanner endpoint without credentials, query or fragment")]
    Endpoint,
    #[error("Local AirScan discovery failed")]
    Discovery(#[from] mdns_sd::Error),
    #[error("AirScan request failed")]
    Request(#[from] Box<ureq::Error>),
    #[error("AirScan returned HTTP {0}")]
    Status(u16),
    #[error("Invalid scanner capabilities")]
    Xml(#[from] roxmltree::Error),
    #[error("The scanner did not advertise a compatible input and raster format")]
    Capabilities,
    #[error("The scanner returned a missing or unexpected job address")]
    Job,
    #[error("Could not decode the scanned image")]
    Decode(#[from] image::ImageError),
    #[error("Could not store the scanned page")]
    Page(#[from] crate::DocumentError),
}
impl From<ureq::Error> for NetworkError {
    fn from(error: ureq::Error) -> Self {
        Self::Request(Box::new(error))
    }
}
