use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use time::OffsetDateTime;

use crate::failure::Failure;
use crate::folder::Folder;

const FOLDER: &str = "migrations";
const DATABASES: [&str; 3] = ["postgresql", "mysql", "sqlite"];

pub(super) struct Migrations<'project> {
    root: &'project Path,
    folder: String,
}

impl<'project> Migrations<'project> {
    /// A project made for one database keeps all its migrations in the folder of this database.
    pub(super) fn new(root: &'project Path) -> Self {
        let folder = DATABASES
            .iter()
            .map(|database| format!("{FOLDER}/{database}"))
            .find(|folder| root.join(folder).is_dir())
            .unwrap_or_else(|| FOLDER.to_owned());

        Self { root, folder }
    }

    pub(super) fn file_that_creates(&self, table: &str) -> Result<Option<String>, Failure> {
        let failure = || Failure::during(format!("Cannot read {}", self.folder));
        let entries = match fs::read_dir(self.root.join(&self.folder)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            entries => entries.map_err(failure())?,
        };

        for entry in entries {
            let name = entry.map_err(failure())?.file_name();
            let name = name.to_string_lossy();

            if creates(&name, table) {
                return Ok(Some(format!("{}/{name}", self.folder)));
            }
        }

        Ok(None)
    }

    pub(super) fn write(&self, table: &str, text: &str) -> Result<String, Failure> {
        let folder = Folder::new(self.root);

        if folder.may_lead_outside(&self.folder) {
            return Err(Failure::refused(format!(
                "{} is a link, so it stays as it is.",
                self.folder
            )));
        }

        let file = format!("{}/{}_create_{table}.sql", self.folder, now());
        folder.write(&file, text)?;

        Ok(file)
    }
}

/// The name of a database can stand before `.sql`, in a migration that is only for this one.
fn creates(file: &str, table: &str) -> bool {
    file.strip_suffix(".sql")
        .and_then(|name| name.split('.').next())
        .and_then(|name| name.strip_suffix(table))
        .and_then(|name| name.strip_suffix("create_"))
        .is_some_and(|date| date.is_empty() || date.ends_with('_'))
}

/// The time comes first in the name, and in UTC, so the files keep their order everywhere.
fn now() -> String {
    let now = OffsetDateTime::now_utc();

    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_file_of_a_table_by_its_name() {
        for file in [
            "20260101_000000_create_jobs.sql",
            "20260101_000000_create_jobs.mysql.sql",
            "create_jobs.sql",
        ] {
            assert!(creates(file, "jobs"), "{file}");
        }
    }

    #[test]
    fn does_not_take_a_near_name_for_the_file_of_a_table() {
        for file in [
            "20260101_000000_create_print_jobs.sql",
            "20260101_000000_create_jobs_index.sql",
            "20260101_000000_recreate_jobs.sql",
            "20260101_000000_create_jobs.md",
        ] {
            assert!(!creates(file, "jobs"), "{file}");
        }
    }
}
