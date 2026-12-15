use super::AirScanModeMismatch;
use std::io;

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
    /// The page exceeded the time allowed for polling and receiving all bytes.
    #[error("The scanner did not finish sending the page in time")]
    PageTimeout,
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
    /// The decoded samples do not meet the negotiated mode or the image is unreadable.
    #[error("The scanner returned incompatible image data")]
    Decode(#[from] image::ImageError),
    /// The decoded page could not be staged locally.
    #[error("Could not store the scanned page")]
    Page(#[from] crate::DocumentError),
}

impl NetworkError {
    /// Reports an expired polling, transfer or HTTP transport deadline.
    pub fn is_timeout(&self) -> bool {
        match self {
            Self::ReadyTimeout | Self::PageTimeout => true,
            Self::Request(error) => match error.as_ref() {
                ureq::Error::Timeout(_) => true,
                ureq::Error::Io(error) => error.kind() == io::ErrorKind::TimedOut,
                _ => false,
            },
            _ => false,
        }
    }

    /// Returns the affected page and actual samples for a high-depth transfer mismatch.
    ///
    /// An unreadable image or an unrelated transfer failure returns `None`.
    pub fn mode_mismatch(&self) -> Option<&AirScanModeMismatch> {
        let Self::Decode(image::ImageError::IoError(error)) = self else {
            return None;
        };
        error.get_ref()?.downcast_ref()
    }
}

impl From<AirScanModeMismatch> for NetworkError {
    fn from(mismatch: AirScanModeMismatch) -> Self {
        // The image decoded correctly. The device sent invalid data for this transfer.
        let error = io::Error::new(io::ErrorKind::InvalidData, mismatch);
        Self::Decode(image::ImageError::IoError(error))
    }
}

impl From<ureq::Error> for NetworkError {
    fn from(error: ureq::Error) -> Self {
        Self::Request(Box::new(error))
    }
}
