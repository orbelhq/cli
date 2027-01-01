use std::collections::BTreeMap;

use super::database::Database;
use super::server_settings::ServerSettings;
use crate::docker::service::Service;

/// What `deploy/` needs to know of the project.
pub(super) struct Deployment {
    pub(super) name: String,
    pub(super) extensions: String,
    pub(super) database: Database,
    pub(super) others: Vec<Service>,
    pub(super) settings: ServerSettings,
}

impl Deployment {
    pub(super) fn files(&self) -> BTreeMap<String, String> {
        [
            ("Dockerfile", self.dockerfile()),
            (
                "Dockerfile.dockerignore",
                include_str!("files/Dockerfile.dockerignore").to_owned(),
            ),
            (".gitignore", "*.env\n".to_owned()),
            ("compose.yaml", self.compose_file()),
        ]
        .into_iter()
        .map(|(name, text)| (format!("deploy/{name}"), text))
        .chain(self.settings.files())
        .collect()
    }

    fn dockerfile(&self) -> String {
        include_str!("files/Dockerfile")
            .replace("{extensions}", &self.extensions)
            .replace("{tools}\n", self.database.tools())
    }

    fn compose_file(&self) -> String {
        let dependencies = self.for_each_service(|service| {
            format!(
                "    {}:\n      condition: service_healthy\n",
                service.name()
            )
        });
        let services =
            self.for_each_service(|service| format!("{}\n", service.definition_on_a_server()));
        let volumes = self.for_each_service(|service| {
            let name = service.keeps_data().then(|| service.name());

            name.map_or_else(String::new, |name| format!("  {name}:\n"))
        });

        include_str!("files/compose.yaml")
            .replace("{name}", &self.name)
            .replace("{dependencies}", &dependencies)
            .replace("{services}\n", &services)
            .replace("{volumes}\n", &volumes)
            .replace("{accounts}\n", self.database.accounts())
    }

    fn for_each_service(&self, lines: impl Fn(Service) -> String) -> String {
        [self.database.service()]
            .into_iter()
            .chain(self.others.iter().copied())
            .map(lines)
            .collect()
    }
}
