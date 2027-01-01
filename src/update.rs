use std::collections::BTreeMap;

use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::project::migrations::Migrations;
use crate::watchdog::interruption::Interruption;
use crate::{ai, composer};

const VENDOR: &str = "orbel/";

/// Each step can run again, so a command that was cut finishes its work the next time.
pub(crate) fn update() -> Result<String, Failure> {
    let project = Project::find_to_update()?;
    Folder::new(&project.root).refuse_a_link("vendor")?;
    Migrations::new(&project).refuse_a_link()?;

    let versions = project.versions_in_vendor()?;
    update_packages(&project)?;
    let mut answer = compare(&versions, &project.versions_in_vendor()?);

    // What is done stays done, so the person reads it before the failure.
    match write_what_the_version_needs(&project, &mut answer) {
        Ok(()) => Ok(answer),
        Err(failure) => Err(Failure::refused(format!(
            "{answer}{failure}\nThen run again: orbel update"
        ))),
    }
}

fn write_what_the_version_needs(project: &Project, answer: &mut String) -> Result<(), Failure> {
    project.refuse_an_unknown_version()?;
    write_missing_tables(project, answer)?;
    *answer += &ai::sync(project)?;

    Ok(())
}

fn update_packages(project: &Project) -> Result<(), Failure> {
    let words = [
        "update",
        "orbel/*",
        "--with-all-dependencies",
        "--no-interaction",
    ];
    let interruption = Interruption::listen()?;
    let has_succeeded = composer::run(&project.root, &words, || interruption.is_received())?;

    if interruption.is_received() {
        return Err(Failure::refused(
            "Stopped. To finish, run again: orbel update",
        ));
    }

    has_succeeded.then_some(()).ok_or_else(|| {
        Failure::refused(
            "Composer stopped before the end. Correct what it says above, then run again: orbel \
             update",
        )
    })
}

fn compare(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> String {
    after
        .iter()
        .filter(|(package, _)| package.starts_with(VENDOR))
        .map(|(package, version)| match before.get(package) {
            Some(previous) if previous != version => {
                format!("{package} goes from {previous} to {version}.\n")
            }
            _ => format!("{package} is at {version}.\n"),
        })
        .collect()
}

fn write_missing_tables(project: &Project, answer: &mut String) -> Result<(), Failure> {
    let migrations = Migrations::new(project);

    for table in project.tables_of_every_project()? {
        if migrations.file_that_creates(&table)?.is_none() {
            let migration = migrations.prepare(&table)?;
            migration.write()?;
            *answer += &migration.answer();
        }
    }

    Ok(())
}
