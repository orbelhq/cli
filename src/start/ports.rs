use std::env::temp_dir;
use std::fs::File;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener};

use crate::failure::Failure;
use crate::settings::Settings;

const DEFAULT_PORTS: [(&str, u16); 3] = [
    ("PORT", 8000),
    ("METRICS_PORT", 9464),
    ("METRICS_WORKER_PORT", 9465),
];

pub(super) struct Ports {
    requested: Vec<u16>,
    reserved: Vec<Port>,
}

struct Port {
    number: u16,
    /// Linux lets two servers share a port without an error, so a locked file reserves it.
    _lock: File,
}

impl Ports {
    pub(super) fn reserve(settings: &Settings, previous: Option<Self>) -> Result<Self, Failure> {
        let requested = requested(settings)?;

        if let Some(previous) = previous.filter(|previous| previous.requested == requested) {
            return Ok(previous);
        }

        let reserved = requested
            .iter()
            .map(|first| reserve_next_free(*first))
            .collect::<Result<_, _>>()?;

        Ok(Self {
            requested,
            reserved,
        })
    }

    pub(super) fn environment_variables(&self) -> impl Iterator<Item = (&'static str, String)> {
        DEFAULT_PORTS
            .iter()
            .zip(&self.reserved)
            .map(|((name, _), port)| (*name, port.number.to_string()))
    }

    pub(super) fn api_port(&self) -> u16 {
        self.reserved.first().map_or(0, |port| port.number)
    }
}

fn requested(settings: &Settings) -> Result<Vec<u16>, Failure> {
    DEFAULT_PORTS
        .iter()
        .map(|(name, default)| read(settings.value(name), name, *default))
        .collect()
}

fn read(value: Option<String>, name: &str, default: u16) -> Result<u16, Failure> {
    let Some(value) = value else {
        return Ok(default);
    };

    match value.parse() {
        Ok(port) if port > 0 => Ok(port),
        _ => Err(Failure::refused(format!(
            "{name} is \"{value}\". Write a number from 1 to 65535."
        ))),
    }
}

fn reserve_next_free(first: u16) -> Result<Port, Failure> {
    (first..=u16::MAX).find_map(reserve).ok_or_else(|| {
        Failure::refused(format!(
            "No port is free from {first}. Write a smaller one in .env."
        ))
    })
}

fn reserve(number: u16) -> Option<Port> {
    let path = temp_dir().join(format!("orbel-port-{number}.lock"));
    // Another user of this machine may own the file, so reading comes first.
    let lock = File::open(&path).or_else(|_| File::create(&path)).ok()?;
    lock.try_lock().ok()?;

    is_free(number).then_some(Port {
        number,
        _lock: lock,
    })
}

/// A server listens on every address or on this machine only: both must be free.
fn is_free(port: u16) -> bool {
    let addresses: [IpAddr; 3] = [
        Ipv6Addr::UNSPECIFIED.into(),
        Ipv4Addr::UNSPECIFIED.into(),
        Ipv4Addr::LOCALHOST.into(),
    ];

    addresses
        .iter()
        .all(|address| match TcpListener::bind((*address, port)) {
            Ok(_) => true,
            // Without IPv6, nobody can listen there.
            Err(error) => !matches!(
                error.kind(),
                ErrorKind::AddrInUse | ErrorKind::PermissionDenied
            ),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_is_reserved_once() {
        let first = reserve(47_100).unwrap();

        assert!(reserve(first.number).is_none());
        drop(first);
        assert!(reserve(47_100).is_some());
    }

    #[test]
    fn a_port_that_another_program_uses_is_not_free() {
        let other = TcpListener::bind("127.0.0.1:0").unwrap();

        assert!(reserve(other.local_addr().unwrap().port()).is_none());
    }

    #[test]
    fn refuses_a_port_that_does_not_exist() {
        for value in ["0", "65536", "http", ""] {
            let refused = read(Some(value.to_owned()), "PORT", 8000).unwrap_err();

            assert_eq!(
                refused.to_string(),
                format!("PORT is \"{value}\". Write a number from 1 to 65535.")
            );
        }

        assert_eq!(
            read(Some("65535".to_owned()), "PORT", 8000).unwrap(),
            65_535
        );
    }
}
