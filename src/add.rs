mod api_keys;
mod migrations;
mod setting_files;
mod store;

use std::ffi::OsString;

use migrations::Migrations;
use store::{CACHE, IDEMPOTENCY, Store, StoredFeature};

use crate::docker::service::Service;
use crate::failure::Failure;
use crate::project::Project;

const USAGE: &str = "\
Write one of these lines:
orbel add jobs
orbel add feature-flags
orbel add files
orbel add webhooks
orbel add push
orbel add api-keys
orbel add idempotency
orbel add idempotency --store redis
orbel add cache
orbel add cache --store redis
orbel add cache --store memcached";

pub(crate) fn add(project: &Project, arguments: &[OsString]) -> Result<String, Failure> {
    let (name, options) = arguments.split_first().ok_or_else(wrong_usage)?;

    let name = name.to_string_lossy();

    match name.as_ref() {
        "idempotency" => turn_on(project, &IDEMPOTENCY, options),
        "cache" => turn_on(project, &CACHE, options),
        _ if !options.is_empty() => Err(wrong_usage()),
        "api-keys" => api_keys::turn_on(project),
        service if Service::parse(service).is_ok() => Err(Failure::WrongUsage(format!(
            "{service} is a Docker service. Run: orbel docker add {service}"
        ))),
        feature => add_table(project, only_table_of(feature).ok_or_else(wrong_usage)?),
    }
}

/// These features need one table, and no setting.
fn only_table_of(feature: &str) -> Option<&'static str> {
    match feature {
        "jobs" => Some("background_jobs"),
        "feature-flags" => Some("feature_flags"),
        "files" => Some("stored_files"),
        "webhooks" => Some("received_webhooks"),
        "push" => Some("push_devices"),
        _ => None,
    }
}

fn turn_on(
    project: &Project,
    feature: &StoredFeature,
    options: &[OsString],
) -> Result<String, Failure> {
    let store = match options {
        [] => Some(Store::Database),
        [option, name] if option == "--store" => feature.store(&name.to_string_lossy()),
        _ => None,
    };

    feature.turn_on(project, store.ok_or_else(wrong_usage)?)
}

fn wrong_usage() -> Failure {
    Failure::WrongUsage(USAGE.to_owned())
}

fn add_table(project: &Project, table: &str) -> Result<String, Failure> {
    let migrations = Migrations::new(project);

    if let Some(file) = migrations.file_that_creates(table)? {
        return Err(Failure::refused(format!(
            "The table {table} is already in {file}, so nothing was written."
        )));
    }

    migrations.prepare(table)?.write()
}
