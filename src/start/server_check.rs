use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::failure::Failure;
use crate::settings::Settings;

const TIMEOUT: Duration = Duration::from_secs(3);

/// A wrong address is easier to understand here than in the error of a driver.
pub(super) fn refuse_a_silent_server(settings: &Settings) -> Result<(), Failure> {
    for name in ["DATABASE_URL", "REDIS_URL", "MEMCACHED_URL"] {
        let server = settings.value(name).and_then(|url| Server::read(&url));

        if let Some(server) = server.filter(|server| !server.answers()) {
            return Err(Failure::refused(format!(
                "{} does not answer at {}:{}. Start it, or change the line {name} in .env.",
                server.product, server.host, server.port
            )));
        }
    }

    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct Server {
    product: &'static str,
    host: String,
    port: u16,
}

impl Server {
    /// The kernel explains an address that is badly written.
    fn read(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://")?;
        let (product, default_port) = match scheme {
            "postgresql" => ("PostgreSQL", 5432),
            "mysql" => ("MySQL", 3306),
            "redis" | "rediss" => ("Redis", 6379),
            "memcached" => ("Memcached", 11211),
            _ => return None,
        };
        let authority = rest.split(['/', '?', '#']).next()?;

        // A password that is badly written: a part of it would look like the server.
        if rest.trim_start_matches(authority).contains('@') {
            return None;
        }

        let server = authority
            .rsplit_once('@')
            .map_or(authority, |(_, server)| server);
        let (host, port) = match server.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
            _ => (server, default_port),
        };

        (!host.is_empty()).then(|| Self {
            product,
            host: host.to_owned(),
            port,
        })
    }

    fn answers(&self) -> bool {
        let host = self.host.trim_start_matches('[').trim_end_matches(']');

        (host, self.port).to_socket_addrs().is_ok_and(|addresses| {
            addresses
                .into_iter()
                .any(|address| TcpStream::connect_timeout(&address, TIMEOUT).is_ok())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_server_in_an_address() {
        let addresses = [
            ("postgresql://app:p%40ss@db.test/shop", "db.test", 5432),
            ("mysql://app@db.test:3307/shop?ssl=1", "db.test", 3307),
            ("redis://[::1]", "[::1]", 6379),
            ("rediss://[::1]:6380/0", "[::1]", 6380),
            ("memcached://cache", "cache", 11211),
        ];

        for (address, host, port) in addresses {
            let server = Server::read(address).unwrap();

            assert_eq!((server.host.as_str(), server.port), (host, port));
        }
    }

    #[test]
    fn leaves_the_rest_to_the_kernel() {
        for address in [
            "sqlite:data/app.db",
            "",
            "mysql://app@db:port/shop",
            "redis://",
            "mysql://app:1#a@db/shop",
        ] {
            assert_eq!(Server::read(address), None);
        }
    }
}
