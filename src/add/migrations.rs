use std::fs;
use std::io::{self, ErrorKind};

use time::OffsetDateTime;

use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;

const FOLDER: &str = "migrations";
const DATABASES: [&str; 3] = ["postgresql", "mysql", "sqlite"];

pub(super) struct Migrations<'project> {
    project: &'project Project,
}

impl<'project> Migrations<'project> {
    pub(super) fn new(project: &'project Project) -> Self {
        Self { project }
    }

    pub(super) fn file_that_creates(&self, table: &str) -> Result<Option<String>, Failure> {
        for folder in database_folders().chain([FOLDER.to_owned()]) {
            let names = self.file_names(&folder)?;

            if let Some(name) = names.iter().find(|name| creates(name, table)) {
                return Ok(Some(format!("{folder}/{name}")));
            }
        }

        Ok(None)
    }

    /// The core reads the table, and the project owns the migration that creates it.
    pub(super) fn prepare(&self, table: &str) -> Result<NewMigration<'project>, Failure> {
        self.prepare_with(table, self.project.migration_stub(table)?)
    }

    pub(super) fn prepare_with(
        &self,
        table: &str,
        text: String,
    ) -> Result<NewMigration<'project>, Failure> {
        let folder = self.folder();

        if Folder::new(&self.project.root).may_lead_outside(&folder) {
            return Err(Failure::refused(format!(
                "{folder} is a link, so it stays as it is."
            )));
        }

        Ok(NewMigration {
            project: self.project,
            file: format!(
                "{folder}/{}_create_{table}.sql",
                date(OffsetDateTime::now_utc())
            ),
            text,
        })
    }

    pub(super) fn prepare_missing(
        &self,
        tables: &[&str],
    ) -> Result<Vec<NewMigration<'project>>, Failure> {
        let mut missing = Vec::new();

        for table in tables {
            if self.file_that_creates(table)?.is_none() {
                missing.push(self.prepare(table)?);
            }
        }

        Ok(missing)
    }

    pub(super) fn refuse_existing(&self, table: &str) -> Result<(), Failure> {
        self.file_that_creates(table)?.map_or(Ok(()), |file| {
            Err(Failure::refused(format!(
                "The table {table} is already in {file}, so nothing was written."
            )))
        })
    }

    /// A project made for one database keeps all its migrations in the folder of this database.
    fn folder(&self) -> String {
        database_folders()
            .find(|folder| self.project.root.join(folder).is_dir())
            .unwrap_or_else(|| FOLDER.to_owned())
    }

    fn file_names(&self, folder: &str) -> Result<Vec<String>, Failure> {
        let failure = || Failure::during(format!("Cannot read {folder}"));

        match fs::read_dir(self.project.root.join(folder)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            entries => entries
                .map_err(failure())?
                .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
                .collect::<io::Result<_>>()
                .map_err(failure()),
        }
    }
}

pub(super) struct NewMigration<'project> {
    project: &'project Project,
    file: String,
    text: String,
}

impl NewMigration<'_> {
    pub(super) fn write(&self) -> Result<String, Failure> {
        self.create()?;

        Ok(self.answer())
    }

    pub(super) fn create(&self) -> Result<(), Failure> {
        Folder::new(&self.project.root).write(&self.file, &self.text)
    }

    pub(super) fn answer(&self) -> String {
        format!("{} is written. orbel start creates its table.\n", self.file)
    }

    pub(super) fn delete(&self) -> Result<(), Failure> {
        if self.project.root.join(&self.file).exists() {
            return Folder::new(&self.project.root).delete(&self.file);
        }

        Ok(())
    }
}

fn database_folders() -> impl Iterator<Item = String> {
    DATABASES
        .iter()
        .map(|database| format!("{FOLDER}/{database}"))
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
fn date(now: OffsetDateTime) -> String {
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

    #[test]
    fn writes_the_date_from_the_year_to_the_second() {
        let moment = OffsetDateTime::from_unix_timestamp(1_767_323_045).unwrap();

        assert_eq!(date(moment), "20260102_030405");
    }
}
