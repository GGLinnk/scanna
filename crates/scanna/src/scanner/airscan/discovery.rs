use super::{NetworkError, Scanner, ScannerError};
use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const SERVICES: [(&str, &str); 2] = [
    ("_uscan._tcp.local.", "http"),
    ("_uscans._tcp.local.", "https"),
];
const POLL: Duration = Duration::from_millis(50);

/// Browses local DNS-SD advertisements for eSCL services for the requested interval.
///
/// Discovery never starts a scan or submits a job to an advertised address.
pub fn discover_airscan(timeout: Duration) -> Result<Vec<Scanner>, ScannerError> {
    let daemon = ServiceDaemon::new().map_err(NetworkError::from)?;
    let mut devices = BTreeMap::new();
    let result = (|| -> Result<(), NetworkError> {
        let mut receivers = Vec::new();
        for (service, scheme) in SERVICES {
            receivers.push((scheme, daemon.browse(service)?));
        }
        let start = Instant::now();
        while start.elapsed() < timeout {
            for (scheme, receiver) in &receivers {
                let remaining = timeout.saturating_sub(start.elapsed());
                let Ok(ServiceEvent::ServiceResolved(info)) =
                    receiver.recv_timeout(POLL.min(remaining))
                else {
                    continue;
                };
                let resource = info
                    .get_property_val_str("rs")
                    .unwrap_or("eSCL")
                    .trim_matches('/');
                let host = info.host.trim_end_matches('.');
                if host.is_empty()
                    || host.contains(['/', ':', '@', '?', '#'])
                    || resource.split('/').any(|part| part == "..")
                {
                    continue;
                }
                let address = if *scheme == "http" {
                    info.get_addresses_v4()
                        .iter()
                        .min()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| host.to_owned())
                } else {
                    host.to_owned()
                };
                let url = format!("{scheme}://{address}:{}/{resource}", info.port);
                if let Ok(mut device) = Scanner::airscan(&url) {
                    let name = info.get_property_val_str("ty").unwrap_or(host);
                    device.label = format!("{name} · AirScan");
                    devices.insert(device.id.clone(), device);
                }
            }
        }
        Ok(())
    })();
    daemon.shutdown().map_err(NetworkError::from)?;
    result?;
    Ok(devices.into_values().collect())
}
