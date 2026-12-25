use crate::ConnectionError;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// What OBS suggests in its WebSocket server settings.
pub const DEFAULT_OBS_PORT: u16 = 4455;

/// Whether OBS may run on another computer.
///
/// The connection is not encrypted. The password itself is never sent, but others in the same
/// network can read the scene and source names and disturb the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RemoteAccess {
    #[default]
    Deny,
    /// Only after the user has chosen it for this address.
    Allow,
}

/// Where OBS listens. Never looks up a host name, so a name cannot lead to another computer.
#[derive(Clone, PartialEq, Eq)]
pub struct ObsEndpoint {
    host: Host,
    port: u16,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Host {
    Localhost,
    Address(IpAddr),
}

impl ObsEndpoint {
    /// This computer.
    pub fn local(port: u16) -> Self {
        Self {
            host: Host::Localhost,
            port,
        }
    }

    /// `host` is `localhost` or an IP address. Everything but this computer needs
    /// [`RemoteAccess::Allow`].
    pub fn new(host: &str, port: u16, remote: RemoteAccess) -> Result<Self, ConnectionError> {
        if port == 0 {
            return Err(ConnectionError::InvalidAddress);
        }
        let host = host.trim();
        if host.eq_ignore_ascii_case("localhost") {
            return Ok(Self::local(port));
        }
        let address: IpAddr = host.parse().map_err(|_| ConnectionError::InvalidAddress)?;
        if !address.is_loopback() && remote == RemoteAccess::Deny {
            return Err(ConnectionError::RemoteNotAllowed);
        }
        Ok(Self {
            host: Host::Address(address),
            port,
        })
    }

    pub fn is_local(&self) -> bool {
        match self.host {
            Host::Localhost => true,
            Host::Address(address) => address.is_loopback(),
        }
    }

    /// In the order they should be tried.
    pub(super) fn addresses(&self) -> Vec<SocketAddr> {
        let hosts = match self.host {
            Host::Localhost => vec![Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()],
            Host::Address(address) => vec![address],
        };
        hosts
            .into_iter()
            .map(|host| SocketAddr::new(host, self.port))
            .collect()
    }
}

impl Default for ObsEndpoint {
    fn default() -> Self {
        Self::local(DEFAULT_OBS_PORT)
    }
}

/// Leaves out the address, which describes the user's home network.
impl fmt::Debug for ObsEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObsEndpoint")
            .field("is_local", &self.is_local())
            .field("port", &self.port)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RemoteAccess::{Allow, Deny};

    #[test]
    fn this_computer_needs_no_permission() {
        assert_eq!(ObsEndpoint::default(), ObsEndpoint::local(4455));
        for host in ["localhost", " LocalHost ", "127.0.0.1", "127.1.2.3", "::1"] {
            let endpoint = ObsEndpoint::new(host, 4455, Deny).unwrap();
            assert!(endpoint.is_local());
            for address in endpoint.addresses() {
                assert!(address.ip().is_loopback());
                assert_eq!(address.port(), 4455);
            }
        }
    }

    #[test]
    fn other_computers_need_permission() {
        for host in ["192.0.2.7", "0.0.0.0", "::", "::ffff:127.0.0.1", "fe80::1"] {
            assert_eq!(
                ObsEndpoint::new(host, 4455, Deny),
                Err(ConnectionError::RemoteNotAllowed),
                "{host}"
            );
        }
        let remote = ObsEndpoint::new("192.0.2.7", 4455, Allow).unwrap();
        assert!(!remote.is_local());
        assert_eq!(remote.addresses(), ["192.0.2.7:4455".parse().unwrap()]);
        assert!(!format!("{remote:?}").contains("192"));
    }

    #[test]
    fn names_and_addresses_with_extra_parts_are_refused() {
        for host in [
            "",
            "localhost.example.com",
            "127.0.0.1.example.com",
            "127.0.0.1:4455",
            "ws://127.0.0.1",
            "127.1",
        ] {
            assert_eq!(
                ObsEndpoint::new(host, 4455, Allow),
                Err(ConnectionError::InvalidAddress),
                "{host}"
            );
        }
        assert_eq!(
            ObsEndpoint::new("localhost", 0, Allow),
            Err(ConnectionError::InvalidAddress)
        );
    }
}
