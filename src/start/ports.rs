use std::env::temp_dir;
use std::fs::File;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener};

use crate::failure::Failure;
use crate::settings::Settings;

/// The settings that open a port, and what each one is at the start.
const NAMES: [(&str, u16); 3] = [
    ("PORT", 8000),
    ("METRICS_PORT", 9464),
    ("WORKER_METRICS_PORT", 9465),
];

/// The ports of one project, kept until the end of its start: no other start takes them.
pub(super) struct Ports {
    wanted: Vec<u16>,
    taken: Vec<Port>,
}

struct Port {
    number: u16,
    /// Two servers can share a port without an error on Linux, so a locked file says that it is taken.
    _lock: File,
}

impl Ports {
    /// Keeps the ports of before, unless the settings ask for others. Takes the next free one when a port is used.
    pub(super) fn take(settings: &Settings, before: Option<Self>) -> Result<Self, Failure> {
        let wanted = wanted(settings)?;

        if let Some(before) = before.filter(|before| before.wanted == wanted) {
            return Ok(before);
        }

        let taken = wanted
            .iter()
            .map(|first| next_free(*first))
            .collect::<Result<_, _>>()?;

        Ok(Self { wanted, taken })
    }

    pub(super) fn to_give(&self) -> impl Iterator<Item = (&'static str, String)> {
        NAMES
            .iter()
            .zip(&self.taken)
            .map(|((name, _), port)| (*name, port.number.to_string()))
    }

    /// The port of the API.
    pub(super) fn api(&self) -> u16 {
        self.taken.first().map_or(0, |port| port.number)
    }
}

fn wanted(settings: &Settings) -> Result<Vec<u16>, Failure> {
    NAMES
        .iter()
        .map(|(name, usual)| read(settings.value(name), name, *usual))
        .collect()
}

fn read(value: Option<String>, name: &str, usual: u16) -> Result<u16, Failure> {
    let Some(value) = value else {
        return Ok(usual);
    };

    match value.parse() {
        Ok(port) if port > 0 => Ok(port),
        _ => Err(Failure::refused(format!(
            "{name} is \"{value}\". Write a number from 1 to 65535."
        ))),
    }
}

fn next_free(first: u16) -> Result<Port, Failure> {
    (first..=u16::MAX).find_map(take).ok_or_else(|| {
        Failure::refused(format!(
            "No port is free from {first}. Write a smaller one in .env."
        ))
    })
}

fn take(number: u16) -> Option<Port> {
    let path = temp_dir().join(format!("orbel-port-{number}.lock"));
    // Opened to read first: the file may belong to another user of this machine.
    let lock = File::open(&path).or_else(|_| File::create(&path)).ok()?;
    lock.try_lock().ok()?;

    is_free(number).then_some(Port {
        number,
        _lock: lock,
    })
}

/// A server may listen on every address or on this machine only: both must be free.
fn is_free(port: u16) -> bool {
    let places: [IpAddr; 3] = [
        Ipv6Addr::UNSPECIFIED.into(),
        Ipv4Addr::UNSPECIFIED.into(),
        Ipv4Addr::LOCALHOST.into(),
    ];

    places
        .iter()
        .all(|place| match TcpListener::bind((*place, port)) {
            Ok(_) => true,
            // A machine without IPv6 cannot listen there, and nobody else can.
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
    fn a_port_is_taken_once() {
        let first = take(47_100).unwrap();

        assert!(take(first.number).is_none());
        drop(first);
        assert!(take(47_100).is_some());
    }

    #[test]
    fn a_port_that_another_program_uses_is_not_free() {
        let other = TcpListener::bind("127.0.0.1:0").unwrap();

        assert!(take(other.local_addr().unwrap().port()).is_none());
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
