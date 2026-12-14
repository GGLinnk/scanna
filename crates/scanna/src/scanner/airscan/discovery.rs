use super::{NetworkError, Scanner, ScannerError};
use mdns_sd::{ResolvedService, ServiceDaemon, ServiceEvent};
use std::{
    collections::BTreeMap,
    net::IpAddr,
    time::{Duration, Instant},
};

const SERVICES: [(&str, &str); 2] = [
    ("_uscan._tcp.local.", "http"),
    ("_uscans._tcp.local.", "https"),
];
const POLL: Duration = Duration::from_millis(50);

/// Browses local DNS-SD advertisements for eSCL services for the requested interval.
///
/// Each service contributes only its current endpoint.
/// Multiple names can share one endpoint.
/// Discovery never starts a scan or submits a job to an advertised address.
pub fn discover_airscan(timeout: Duration) -> Result<Vec<Scanner>, ScannerError> {
    let daemon = ServiceDaemon::new().map_err(NetworkError::from)?;
    let mut services = BTreeMap::new();
    let result = (|| -> Result<(), NetworkError> {
        let mut receivers = Vec::new();
        for (service, scheme) in SERVICES {
            receivers.push((scheme, daemon.browse(service)?));
        }
        let start = Instant::now();
        while start.elapsed() < timeout {
            for (scheme, receiver) in &receivers {
                let remaining = timeout.saturating_sub(start.elapsed());
                if let Ok(event) = receiver.recv_timeout(POLL.min(remaining)) {
                    update(&mut services, scheme, event);
                }
            }
            // Include withdrawals queued while the other protocol was waiting.
            for (scheme, receiver) in &receivers {
                for event in receiver.try_iter().take(receiver.len()) {
                    update(&mut services, scheme, event);
                }
            }
        }
        Ok(())
    })();
    daemon.shutdown().map_err(NetworkError::from)?;
    result?;
    Ok(endpoints(services))
}

fn update(services: &mut BTreeMap<String, Scanner>, scheme: &str, event: ServiceEvent) {
    match event {
        ServiceEvent::ServiceResolved(info) => {
            let name = info.get_fullname().to_ascii_lowercase();
            if let Some(device) = scanner(scheme, &info) {
                services.insert(name, device);
            } else {
                services.remove(&name);
            }
        }
        ServiceEvent::ServiceRemoved(_, name) => {
            services.remove(&name.to_ascii_lowercase());
        }
        _ => {}
    }
}

fn endpoints(services: BTreeMap<String, Scanner>) -> Vec<Scanner> {
    let mut devices: Vec<_> = services.into_values().collect();
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    devices.dedup_by(|a, b| a.id == b.id);
    devices
}

fn scanner(scheme: &str, info: &ResolvedService) -> Option<Scanner> {
    let resource = info
        .get_property_val_str("rs")
        .unwrap_or("eSCL")
        .trim_matches('/');
    let host = info.get_hostname().trim_end_matches('.');
    if host.is_empty()
        || host.contains(['/', '\\', ':', '@', '?', '#'])
        || info.get_port() == 0
        || resource.contains('\\')
        || resource.split('/').any(|part| part == "..")
    {
        return None;
    }
    let address = if scheme == "http" {
        // Link-local IPv6 needs an interface scope that a plain URL cannot preserve.
        info.get_addresses()
            .iter()
            .map(|address| address.to_ip_addr())
            .filter(|address| !address.is_unspecified() && !address.is_multicast())
            .filter(|address| !matches!(address, IpAddr::V6(v6) if v6.is_unicast_link_local()))
            .min()
            .map(|address| match address {
                IpAddr::V4(v4) => v4.to_string(),
                IpAddr::V6(v6) => format!("[{v6}]"),
            })
            .unwrap_or_else(|| host.to_owned())
    } else {
        // TLS validates the advertised host name.
        host.to_owned()
    };
    let url = format!("{scheme}://{address}:{}/{resource}", info.get_port());
    let mut device = Scanner::airscan(&url).ok()?;
    let name = info
        .get_property_val_str("ty")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(host);
    device.label = format!("{name} · AirScan");
    Some(device)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdns_sd::ServiceInfo;

    fn announce(name: &str, addresses: &str, port: u16, resource: &str) -> ServiceEvent {
        let properties = [("rs", resource), ("ty", "Sheet feeder")];
        let info = ServiceInfo::new(
            SERVICES[0].0,
            name,
            "scanner.local.",
            addresses,
            port,
            &properties[..],
        )
        .unwrap()
        .as_resolved_service();
        ServiceEvent::ServiceResolved(Box::new(info))
    }

    fn withdraw(name: &str) -> ServiceEvent {
        ServiceEvent::ServiceRemoved(SERVICES[0].0.into(), format!("{name}.{}", SERVICES[0].0))
    }

    #[test]
    fn changes_and_withdrawals_follow_the_service_even_when_aliases_share_an_address() {
        let mut services = BTreeMap::new();
        for name in ["Desk", "Copy"] {
            update(
                &mut services,
                "http",
                announce(name, "192.0.2.3", 8000, "/scan/"),
            );
        }
        assert_eq!(endpoints(services.clone()).len(), 1);
        update(
            &mut services,
            "http",
            announce("Desk", "192.0.2.3", 8001, "/scan/"),
        );
        assert_eq!(endpoints(services.clone()).len(), 2);
        update(&mut services, "http", withdraw("COPY"));
        let devices = endpoints(services.clone());
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, "escl+http://192.0.2.3:8001/scan");
        assert_eq!(devices[0].label, "Sheet feeder · AirScan");
        update(
            &mut services,
            "http",
            announce("desk", "192.0.2.5", 8001, "/../bad"),
        );
        assert!(services.is_empty());
    }

    #[test]
    fn plain_endpoints_use_a_stable_address_and_keep_scoped_ipv6_on_the_host_name() {
        for (addresses, expected) in [
            ("2001:db8::4,192.0.2.9,192.0.2.3", "192.0.2.3"),
            ("2001:db8::4,2001:db8::2", "[2001:db8::2]"),
            ("fe80::a", "scanner.local"),
        ] {
            let mut services = BTreeMap::new();
            update(
                &mut services,
                "http",
                announce("Desk", addresses, 8080, "/"),
            );
            assert_eq!(
                endpoints(services)[0].id,
                format!("escl+http://{expected}:8080/eSCL")
            );
        }
    }

    #[test]
    fn withdrawing_the_plain_service_preserves_the_secure_host_name() {
        let mut services = BTreeMap::new();
        let secure = ServiceInfo::new(
            SERVICES[1].0,
            "Desk",
            "scanner.local.",
            "2001:db8::7",
            443,
            None,
        )
        .unwrap()
        .as_resolved_service();
        update(
            &mut services,
            "https",
            ServiceEvent::ServiceResolved(Box::new(secure)),
        );
        update(
            &mut services,
            "http",
            announce("Desk", "192.0.2.3", 8080, "/"),
        );
        update(&mut services, "http", withdraw("Desk"));
        let devices = endpoints(services);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, "escl+https://scanner.local/eSCL");
        assert_eq!(devices[0].label, "scanner.local · AirScan");
    }
}
