use std::path::Path;

use super::database::Database;
use crate::add::mcp;
use crate::docker::service::Service;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::random::{random_keys, random_password};
use crate::settings::{Setting, lines_of, parse_setting, value_of, with_setting};

/// The machine of a person needs them, and `compose.yaml` holds the ports of a server.
const LOCAL: [&str; 6] = [
    "ENVIRONMENT",
    "OPENAPI",
    "PORT",
    "METRICS_HOST",
    "METRICS_PORT",
    "METRICS_WORKER_PORT",
];
const PRIVATE_HOSTS: &str = "ALLOWED_PRIVATE_HOSTS";
/// No port of the API is open, so only another container of the project can call it.
const PRIVATE_NETWORKS: &str = "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,fd00::/8";

/// The API never has the secrets of `migrate` and `backup`.
pub(super) struct ServerSettings {
    files: [(String, String); 4],
}

impl ServerSettings {
    pub(super) fn new(root: &Path, database: Database, used: &[Service]) -> Result<Self, Failure> {
        let example = Folder::new(root).read(".env.example")?.unwrap_or_default();
        let [administrator, app, api] = [new_password()?, new_password()?, new_password()?];
        let address = lines_of(&[database.address("app", &app)]) + "\n";
        let mut first_settings = database.first_settings(administrator);
        first_settings.extend([
            Setting::new("APP_PASSWORD", app),
            Setting::new("API_PASSWORD", &api),
        ]);
        let of_docker = [
            database.address("api", &api),
            private_hosts(&example, database),
            Setting::new("TRUSTED_PROXIES", PRIVATE_NETWORKS),
        ]
        .into_iter()
        .chain(public_address(&example))
        .chain(
            used.iter()
                .filter_map(|service| service.setting_on_a_server()),
        );

        Ok(Self {
            files: [
                ("api", settings_of_the_api(&example, of_docker)?),
                ("migrate", address.clone()),
                ("backup", address + include_str!("files/backup.env")),
                (database.service().name(), lines_of(&first_settings) + "\n"),
            ]
            .map(|(name, text)| (format!("deploy/{name}.env"), text)),
        })
    }

    pub(super) fn files(&self) -> impl Iterator<Item = (String, String)> {
        self.files.iter().cloned()
    }

    pub(super) fn names(&self) -> [&str; 4] {
        self.files.each_ref().map(|(name, _)| name.as_str())
    }
}

/// The other settings of the project stay as the example gives them, for the person to read.
fn settings_of_the_api(
    example: &str,
    of_docker: impl Iterator<Item = Setting>,
) -> Result<String, Failure> {
    let of_the_project: Vec<_> = example
        .lines()
        .filter(|line| parse_setting(line).is_some_and(|(name, _)| !LOCAL.contains(&name)))
        .collect();
    let keys = random_keys()?
        .into_iter()
        .map(|(name, key)| Setting::new(name, key));

    Ok(of_docker
        .chain(keys)
        .fold(of_the_project.join("\n"), |text, setting| {
            with_setting(&text, setting.name, &setting.value)
        }))
}

fn private_hosts(example: &str, database: Database) -> Setting {
    let of_the_project = value_of(example, PRIVATE_HOSTS).filter(|hosts| !hosts.is_empty());
    let hosts: Vec<_> = of_the_project
        .into_iter()
        .chain([database.host()])
        .collect();

    Setting::new(PRIVATE_HOSTS, hosts.join(","))
}

/// The one of a machine would send an AI to the wrong place, without an error.
fn public_address(example: &str) -> Option<Setting> {
    value_of(example, mcp::ADDRESS)
        .filter(|address| address.starts_with("http://"))
        .map(|_| Setting::new(mcp::ADDRESS, "https://api.example.com"))
}

fn new_password() -> Result<String, Failure> {
    random_password().map_err(Failure::during("Cannot make a random password"))
}
