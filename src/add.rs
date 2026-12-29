mod created_tables;
mod migrations;

use std::ffi::OsString;

use migrations::Migrations;

use crate::docker::service::Service;
use crate::failure::Failure;
use crate::project::Project;

const USAGE: &str = "\
Write one of these lines:
orbel add jobs
orbel add feature-flags";

pub(crate) fn add(project: &Project, arguments: &[OsString]) -> Result<String, Failure> {
    let wrong_usage = || Failure::WrongUsage(USAGE.to_owned());
    let [name] = arguments else {
        return Err(wrong_usage());
    };

    match name.to_string_lossy().as_ref() {
        "jobs" => add_table(project, "background_jobs"),
        "feature-flags" => add_table(project, "feature_flags"),
        service if Service::parse(service).is_ok() => Err(Failure::WrongUsage(format!(
            "{service} is a Docker service. Run: orbel docker add {service}"
        ))),
        _ => Err(wrong_usage()),
    }
}

/// The core reads the table, and the project owns the migration that creates it.
fn add_table(project: &Project, table: &str) -> Result<String, Failure> {
    let model = project.migration_model(table)?;
    let migrations = Migrations::new(&project.root);

    if let Some(file) = migrations.file_that_creates(table)? {
        return Err(Failure::refused(format!(
            "The table {table} is already in {file}, so nothing was written."
        )));
    }

    let file = migrations.write(table, &model)?;

    Ok(format!(
        "{file} is written. orbel start creates its table.\n"
    ))
}
