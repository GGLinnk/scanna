//! Winsock shutdown prevents future reads but can leave a pending receive blocked.
//! Wait for readiness on a nonblocking socket so job cancellation can wake the reader.

mod defaults;
mod interrupt;
mod socket;

use socket::Socket;
use std::{io, net::TcpStream, time::Instant};
use ureq::unversioned::{
    resolver::DefaultResolver,
    transport::{ConnectionDetails, Connector, RustlsConnector},
};

pub(super) fn agent(config: ureq::config::Config) -> ureq::Agent {
    // Direct connections retain ureq's TLS implementation and trust policy.
    let connector = Direct.chain(RustlsConnector::default());
    ureq::Agent::with_parts(config, connector, DefaultResolver::default())
}

#[derive(Debug)]
struct Direct;

impl Connector for Direct {
    type Out = Socket;

    fn connect(
        &self,
        details: &ConnectionDetails<'_>,
        _: Option<()>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        let start = Instant::now();
        let limit = *details.timeout.after;
        let mut last = ureq::Error::HostNotFound;
        for (index, address) in details.addrs.iter().enumerate() {
            let left = limit.saturating_sub(start.elapsed());
            let addresses = u32::try_from(details.addrs.len() - index).unwrap_or(u32::MAX);
            let share = left / addresses;
            if share.is_zero() {
                return Err(ureq::Error::Timeout(details.timeout.reason));
            }
            match TcpStream::connect_timeout(address, share) {
                Ok(stream) => {
                    stream.set_nodelay(details.config.no_delay())?;
                    stream.set_nonblocking(true)?;
                    return Socket::open(stream, details).map(Some);
                }
                Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                    last = ureq::Error::Timeout(details.timeout.reason);
                }
                Err(error) => last = error.into(),
            }
        }
        Err(last)
    }
}
