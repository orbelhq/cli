use std::path::Path;

use crate::docker;
use crate::docker::service::Service;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::settings::{Setting, lines_of, with_setting};

const EXAMPLE: &str = ".env.example";

/// What the project needs in `.env.example` for the services that the person chose.
pub(super) struct FirstSettings {
    lines: Vec<Setting>,
    /// What the person does, or knows, before the first start.
    advice: String,
}

impl FirstSettings {
    pub(super) fn in_docker(root: &Path, services: &[Service]) -> Result<Self, Failure> {
        let addresses = docker::write_for_a_new_project(root, services)?;

        Ok(Self {
            lines: with_stores(services, addresses),
            advice: "compose.yaml is ready. orbel start starts its services, and stops them.\n"
                .to_owned(),
        })
    }

    pub(super) fn on_this_machine(database: &str, services: &[Service]) -> Self {
        let addresses = services
            .iter()
            .map(|service| service.usual_setting(database));
        let advice = if services.iter().any(|service| service.is_database()) {
            format!(
                "Create the database {database} yourself. After the first orbel start, \
                 write your user and your password in .env, then start again.\n"
            )
        } else {
            String::new()
        };

        Self {
            lines: with_stores(services, addresses.collect()),
            advice,
        }
    }

    pub(super) fn write(&self, root: &Path) -> Result<(), Failure> {
        let folder = Folder::new(root);
        let example = folder.read(EXAMPLE)?.unwrap_or_default();
        let text = self
            .lines
            .iter()
            .fold(example, |text, Setting { name, value }| {
                with_setting(&text, name, value)
            });

        folder.write(EXAMPLE, &text)
    }

    pub(super) fn answer(&self) -> String {
        if self.lines.is_empty() {
            return String::new();
        }

        format!(
            "{EXAMPLE} has these settings, and orbel start copies them to .env:\n\n{}\n\n{}",
            lines_of(&self.lines),
            self.advice
        )
    }
}

/// Each address, then what its service keeps.
fn with_stores(services: &[Service], addresses: Vec<Setting>) -> Vec<Setting> {
    services
        .iter()
        .zip(addresses)
        .flat_map(|(service, address)| [Some(address), store_in(*service)])
        .flatten()
        .collect()
}

/// What the service keeps from the first day.
fn store_in(service: Service) -> Option<Setting> {
    match service {
        Service::Postgresql | Service::Mysql => None,
        Service::Redis => Some(Setting::new("RATE_LIMIT_STORE", "redis")),
        Service::Memcached => Some(Setting::new("CACHE_STORE", "memcached")),
    }
}
