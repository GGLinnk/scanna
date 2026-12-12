mod capabilities;
mod discovery;
mod error;
mod transfer;

use super::{Scanner, ScannerError, Source};
use std::time::Duration;
use url::Url;

pub use discovery::discover_airscan;
pub use error::NetworkError;
pub(super) use transfer::acquire;

pub(super) const PREFIX: &str = "escl+";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;

impl Scanner {
    /// Configures an HTTP or HTTPS eSCL endpoint without contacting it.
    ///
    /// The default service path is /eSCL. Credentials and query strings are rejected.
    pub fn airscan(address: &str) -> Result<Self, NetworkError> {
        let mut url = Url::parse(address.trim())?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(NetworkError::Endpoint);
        }
        if url.path() == "/" {
            url.set_path("/eSCL");
        }
        let endpoint = url.as_str().trim_end_matches('/');
        Ok(Self {
            id: format!("{PREFIX}{endpoint}"),
            label: format!(
                "AirScan · {}",
                url.host_str().ok_or(NetworkError::Endpoint)?
            ),
        })
    }
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(rustls_rustcrypto::provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(REQUEST_TIMEOUT))
        .build()
        .into()
}

fn capabilities(
    client: &ureq::Agent,
    base: &str,
) -> Result<Vec<capabilities::Input>, NetworkError> {
    Scanner::airscan(base)?;
    let mut response = client.get(format!("{base}/ScannerCapabilities")).call()?;
    if !response.status().is_success() {
        return Err(NetworkError::Status(response.status().as_u16()));
    }
    let xml = response
        .body_mut()
        .with_config()
        .limit(MAX_XML_BYTES)
        .read_to_string()?;
    capabilities::parse(&xml)
}

pub(super) fn sources(base: &str) -> Result<Vec<Source>, ScannerError> {
    Ok(capabilities(&agent(), base)?
        .into_iter()
        .map(|input| input.source)
        .collect())
}
