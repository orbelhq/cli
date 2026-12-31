use super::PACKAGE;
use super::sign_in_method::SignInMethod;
use crate::add::migrations::{Migrations, MissingTables};
use crate::failure::Failure;
use crate::project::Project;

pub(super) fn are_there(project: &Project, methods: &[SignInMethod]) -> Result<bool, Failure> {
    let migrations = Migrations::new(project);

    for table in of(methods) {
        if migrations.file_that_creates(table)?.is_none() {
            return Ok(false);
        }
    }

    Ok(true)
}

pub(super) fn missing_for<'project>(
    project: &'project Project,
    methods: &[SignInMethod],
) -> Result<MissingTables<'project>, Failure> {
    Migrations::new(project).prepare_missing(&of(methods), |table| {
        project.stub(PACKAGE, &format!("stubs/create_{table}.sql"))
    })
}

/// Google and Apple share their tables: each one comes once.
fn of(methods: &[SignInMethod]) -> Vec<&'static str> {
    let mut tables = Vec::new();

    for table in methods.iter().flat_map(|method| method.tables()) {
        if !tables.contains(table) {
            tables.push(*table);
        }
    }

    tables
}
