use std::net::{Ipv4Addr, TcpListener};

use super::compose_file::ComposeFile;
use crate::failure::Failure;
use crate::random::random_number;

/// Above the usual ports of the services, and below those that systems give by themselves.
const PORTS: std::ops::Range<u16> = 20_000..30_000;

pub(super) fn free_port(file: &ComposeFile) -> Result<u16, Failure> {
    random_number()
        .map_err(Failure::during("Cannot choose a port"))?
        .to_ne_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| PORTS.start + u16::from_ne_bytes(*bytes) % (PORTS.end - PORTS.start))
        .filter(|port| !file.text.contains(&format!(":{port}:")))
        .find(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, *port)).is_ok())
        .ok_or_else(|| Failure::refused("No port was free. Try again."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_is_above_those_of_the_services() {
        assert!(PORTS.contains(&free_port(&ComposeFile::new("shop")).unwrap()));
    }
}
