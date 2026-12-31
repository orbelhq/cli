mod migrations;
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
orbel add idempotency
orbel add idempotency --store redis
orbel add cache
orbel add cache --store redis
orbel add cache --store memcached";

pub(crate) fn add(project: &Project, arguments: &[OsString]) -> Result<String, Failure> {
    let (name, options) = arguments.split_first().ok_or_else(wrong_usage)?;

    match name.to_string_lossy().as_ref() {
        "idempotency" => turn_on(project, &IDEMPOTENCY, options),
        "cache" => turn_on(project, &CACHE, options),
        _ if !options.is_empty() => Err(wrong_usage()),
        "jobs" => add_table(project, "background_jobs"),
        "feature-flags" => add_table(project, "feature_flags"),
        "files" => add_table(project, "stored_files"),
        "webhooks" => add_table(project, "received_webhooks"),
        "push" => add_table(project, "push_devices"),
        service if Service::parse(service).is_ok() => Err(Failure::WrongUsage(format!(
            "{service} is a Docker service. Run: orbel docker add {service}"
        ))),
        _ => Err(wrong_usage()),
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
