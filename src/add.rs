mod migrations;
mod store;

use std::ffi::OsString;

use migrations::Migrations;
use store::{CACHE, IDEMPOTENCY, Store};

use crate::docker::service::Service;
use crate::failure::Failure;
use crate::project::Project;

const USAGE: &str = "\
Write one of these lines:
orbel add jobs
orbel add feature-flags
orbel add idempotency
orbel add idempotency --store redis
orbel add cache
orbel add cache --store redis";

pub(crate) fn add(project: &Project, arguments: &[OsString]) -> Result<String, Failure> {
    let (name, options) = arguments.split_first().ok_or_else(wrong_usage)?;

    match name.to_string_lossy().as_ref() {
        "idempotency" => IDEMPOTENCY.turn_on(project, parse_store(options)?),
        "cache" => CACHE.turn_on(project, parse_store(options)?),
        _ if !options.is_empty() => Err(wrong_usage()),
        "jobs" => add_table(project, "background_jobs"),
        "feature-flags" => add_table(project, "feature_flags"),
        service if Service::parse(service).is_ok() => Err(Failure::WrongUsage(format!(
            "{service} is a Docker service. Run: orbel docker add {service}"
        ))),
        _ => Err(wrong_usage()),
    }
}

fn parse_store(options: &[OsString]) -> Result<Store, Failure> {
    if options.is_empty() {
        Ok(Store::Database)
    } else if options == ["--store", "redis"] {
        Ok(Store::Redis)
    } else {
        Err(wrong_usage())
    }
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
