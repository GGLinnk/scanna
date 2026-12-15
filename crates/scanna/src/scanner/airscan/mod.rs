mod capabilities;
mod defaults;
mod discovery;
mod error;
mod retry;
mod timeouts;
mod transfer;
mod trust;
#[cfg(windows)]
mod windows;

use super::{Scanner, ScannerError, Source};
use defaults::{CONNECT_TIMEOUT, CONTROL_TIMEOUT, MAX_XML_BYTES};
use url::Url;

pub use discovery::discover_airscan;
pub use error::{AirScanModeMismatch, NetworkError};
pub use timeouts::AirScanTimeouts;
pub(super) use transfer::acquire;

pub(super) const PREFIX: &str = "escl+";

impl Scanner {
    /// Configures an HTTP or HTTPS eSCL endpoint without contacting it.
    ///
    /// The default service path is /eSCL.
    /// Credentials and query strings are rejected.
    /// HTTPS can use a private authority for this exact origin via [Self::set_airscan_trust].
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

fn agent(base: &str, limits: AirScanTimeouts) -> Result<ureq::Agent, NetworkError> {
    Scanner::airscan(base)?;
    let mut tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(rustls_rustcrypto::provider()));
    if let Some(authority) = trust::authority(base)? {
        tls = tls.root_certs(ureq::tls::RootCerts::from([authority]));
    }
    let config = ureq::Agent::config_builder()
        .tls_config(tls.build())
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(limits.headers()))
        .timeout_global(Some(CONTROL_TIMEOUT.max(limits.headers())))
        .build();
    #[cfg(windows)]
    let client = windows::agent(config);
    #[cfg(not(windows))]
    let client = ureq::Agent::new_with_config(config);
    Ok(client)
}

fn capabilities(
    client: &ureq::Agent,
    base: &str,
) -> Result<Vec<capabilities::Input>, NetworkError> {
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
    Ok(
        capabilities(&agent(base, AirScanTimeouts::current())?, base)?
            .into_iter()
            .map(|input| input.source)
            .collect(),
    )
}

pub(super) fn matches(
    source: &Source,
    id: &str,
    resolution: Option<i32>,
    color: Option<i32>,
) -> bool {
    let same_input = source.id == id
        || (defaults::INPUTS.iter().any(|(_, base, _)| id == *base)
            && source
                .id
                .split_once('-')
                .is_some_and(|(base, _)| base == id));
    same_input
        && resolution.is_none_or(|value| {
            source
                .resolution
                .as_ref()
                .is_some_and(|c| c.values.nearest(value) == value)
        })
        && color.is_none_or(|value| {
            source
                .color
                .as_ref()
                .is_some_and(|c| c.values.nearest(value) == value)
        })
}
