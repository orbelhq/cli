mod api_keys;
pub(crate) mod auth;
mod domain_name;
pub(crate) mod jwt;
pub(crate) mod mcp;
mod setting_files;
mod store;

use std::ffi::OsString;

use store::{CACHE, IDEMPOTENCY, Store, StoredFeature};

use crate::docker::service::Service;
use crate::failure::Failure;
use crate::project::Project;
use crate::project::migrations::Migrations;

const USAGE: &str = "\
Write one of these lines:
orbel add auth
orbel add auth --domain Members
orbel add auth --with pin,mfa
orbel add auth --with sms-otp --countries CI,FR
orbel add auth --copy
orbel add jwt --issuer https://login.example.com/staff --audience shop
orbel add mcp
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
        "auth" => auth::add(project, options)?.ok_or_else(wrong_usage),
        "jwt" => jwt::add(project, options)?.ok_or_else(wrong_usage),
        _ if !options.is_empty() => Err(wrong_usage()),
        "mcp" => mcp::install(project),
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

    migrations.refuse_existing(table)?;
    let migration = migrations.prepare(table)?;
    migration.write()?;

    Ok(migration.answer())
}
