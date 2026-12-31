use std::collections::BTreeMap;

use super::names::Names;
use crate::add::auth::package_tables;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::prepared_files::PreparedFiles;
use crate::project::Project;
use crate::project::migrations::{Migrations, NewMigration};

const FILES: [(&str, &str); 12] = [
    (
        "src/{Names}/Domain/{Name}.php",
        include_str!("domain/aggregate.php.stub"),
    ),
    (
        "src/{Names}/Domain/{Name}Id.php",
        include_str!("domain/id.php.stub"),
    ),
    (
        "src/{Names}/Domain/OwnerId.php",
        include_str!("domain/owner_id.php.stub"),
    ),
    (
        "src/{Names}/Domain/{Name}Repository.php",
        include_str!("domain/repository.php.stub"),
    ),
    (
        "src/{Names}/Application/Create{Name}.php",
        include_str!("domain/action.php.stub"),
    ),
    (
        "src/{Names}/Application/Create{Name}Input.php",
        include_str!("domain/input.php.stub"),
    ),
    (
        "src/{Names}/Application/{Name}View.php",
        include_str!("domain/view.php.stub"),
    ),
    (
        "src/{Names}/Application/{Name}Queries.php",
        include_str!("domain/queries.php.stub"),
    ),
    (
        "src/{Names}/Infrastructure/Sql{Name}Repository.php",
        include_str!("domain/sql_repository.php.stub"),
    ),
    (
        "src/{Names}/Infrastructure/Sql{Name}Queries.php",
        include_str!("domain/sql_queries.php.stub"),
    ),
    (
        "src/{Names}/EntryPoints/{Name}Routes.php",
        include_str!("domain/routes.php.stub"),
    ),
    (
        "tests/{Names}/EntryPoints/{Name}RoutesTest.php",
        include_str!("domain/routes_test.php.stub"),
    ),
];

const MIGRATION: &str = include_str!("domain/migration.sql.stub");

/// `orbel add auth` creates it, and so does a project with its own way to sign in.
const TABLE_OF_THE_SESSIONS: &str = "user_sessions";

/// The core creates the table `migrations` itself, and answers at `/v1/devices` and `/v1/sessions`.
const OTHER_NAMES_OF_ORBEL: [&str; 3] = ["devices", "migrations", "sessions"];

pub(super) fn make(project: &Project, names: &Names) -> Result<String, Failure> {
    let table = names.table();
    refuse_a_name_of_orbel(project, &table)?;
    let folders = ["src", "tests"].map(|parent| format!("{parent}/{}", names.domain()));
    folders
        .iter()
        .try_for_each(|folder| refuse_a_place_that_is_taken(project, folder))?;

    let migrations = Migrations::new(project);
    migrations.refuse_existing(&table)?;
    let migration = migrations.prepare_with(&table, names.fill(MIGRATION))?;
    let answer = answer(names, &folders, &migration)
        + sign_in_that_is_missing(&migrations)?.unwrap_or_default();

    let mut files: BTreeMap<String, String> = FILES
        .iter()
        .map(|(place, text)| (names.fill(place), names.fill(text)))
        .collect();
    let mut places = vec![migration.move_into(&mut files)];
    places.extend(folders);
    PreparedFiles::write(&project.root, &files)?.move_to_new(&places)?;

    Ok(answer)
}

fn refuse_a_name_of_orbel(project: &Project, table: &str) -> Result<(), Failure> {
    if table == "users" {
        return Err(Failure::refused(
            "orbel add auth writes the domain of your users, with their sign in, so nothing was \
             written. Run: orbel add auth",
        ));
    }

    let is_taken = OTHER_NAMES_OF_ORBEL.contains(&table)
        || project.is_table_of_the_kernel(table)
        || package_tables::can_write(table);

    if is_taken {
        return Err(Failure::refused(format!(
            "Orbel already uses the name {table}, so nothing was written. Give another name."
        )));
    }

    Ok(())
}

fn refuse_a_place_that_is_taken(project: &Project, folder: &str) -> Result<(), Failure> {
    if Folder::new(&project.root).may_lead_outside(folder) {
        return Err(Failure::refused(format!(
            "{folder} goes through a link, so nothing was written."
        )));
    }

    if project.root.join(folder).exists() {
        return Err(Failure::refused(format!(
            "{folder} is already there, so nothing was written."
        )));
    }

    Ok(())
}

fn answer(names: &Names, folders: &[String; 2], migration: &NewMigration<'_>) -> String {
    let [source, tests] = folders;
    let name = names.aggregate();

    format!(
        "{source} and {tests} are written. A user can create, list and show what is theirs.\n\
         {}\
         {name} has no field yet. Add yours to {name}.php, Create{name}.php, \
         Create{name}Input.php and {name}View.php,\n\
         and their columns to the migration. After orbel start has created the table, a new column \
         needs a new migration.\n",
        migration.answer()
    )
}

fn sign_in_that_is_missing(migrations: &Migrations<'_>) -> Result<Option<&'static str>, Failure> {
    let sessions = migrations.file_that_creates(TABLE_OF_THE_SESSIONS)?;

    Ok(sessions.is_none().then_some(
        "Its addresses are for signed in users, and nobody can sign in yet. Run: orbel add auth\n",
    ))
}
