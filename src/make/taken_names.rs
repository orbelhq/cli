use std::fs::{self, DirEntry};
use std::io;
use std::path::{Path, PathBuf};

use super::names::Names;
use crate::add::auth::package_tables;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::project::migrations::Migrations;

/// The core creates the table `migrations` itself, and answers at `/v1/devices` and `/v1/sessions`.
const OTHER_NAMES_OF_ORBEL: [&str; 3] = ["devices", "migrations", "sessions"];

/// What the project already has comes first: the person knows it better than the names of Orbel.
pub(super) fn refuse(
    project: &Project,
    names: &Names,
    folders: &[String; 2],
) -> Result<(), Failure> {
    folders
        .iter()
        .try_for_each(|folder| refuse_a_folder(project, folder))?;
    refuse_an_action(project, &names.fill("Create{Name}"))?;
    Migrations::new(project).refuse_existing(&names.table())?;

    refuse_the_users(names)?;
    refuse_a_name_of_orbel(project, &names.table())
}

fn refuse_a_folder(project: &Project, folder: &str) -> Result<(), Failure> {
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

/// The core refuses two actions of the same name, even in two domains (L26).
pub(super) fn refuse_an_action(project: &Project, action: &str) -> Result<(), Failure> {
    let source = project.root.join("src");

    if !source.is_dir() {
        return Ok(());
    }
    let found = find_below(&source, &format!("{action}.php"))
        .map_err(Failure::during("Cannot read src"))?;

    found.map_or(Ok(()), |file| {
        let file = file.strip_prefix(&project.root).unwrap_or(&file).display();

        Err(Failure::refused(format!(
            "The project already has {action}, in {file}, so nothing was written. Give another \
             name."
        )))
    })
}

fn find_below(folder: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    for entry in fs::read_dir(folder)? {
        let found = find_at(&entry?, name)?;

        if found.is_some() {
            return Ok(found);
        }
    }

    Ok(None)
}

fn find_at(entry: &DirEntry, name: &str) -> io::Result<Option<PathBuf>> {
    if entry.file_type()?.is_dir() {
        return find_below(&entry.path(), name);
    }

    let has_the_name = entry.file_name().eq_ignore_ascii_case(name);

    Ok(has_the_name.then(|| entry.path()))
}

fn refuse_the_users(names: &Names) -> Result<(), Failure> {
    if names.table() == "users" || names.aggregate().eq_ignore_ascii_case("User") {
        return Err(Failure::refused(
            "orbel add auth writes the domain of your users, with their sign in, so nothing was \
             written. Run: orbel add auth",
        ));
    }

    Ok(())
}

fn refuse_a_name_of_orbel(project: &Project, table: &str) -> Result<(), Failure> {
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
