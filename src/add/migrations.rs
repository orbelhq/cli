use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use time::OffsetDateTime;

use super::created_tables::created_tables;
use crate::failure::Failure;
use crate::folder::Folder;

const FOLDER: &str = "migrations";
const FOLDERS_FOR_ONE_DATABASE: [&str; 3] = ["mysql", "postgresql", "sqlite"];

pub(super) struct Migrations<'project> {
    root: &'project Path,
}

impl<'project> Migrations<'project> {
    pub(super) fn new(root: &'project Path) -> Self {
        Self { root }
    }

    pub(super) fn file_that_creates(&self, table: &str) -> Result<Option<String>, Failure> {
        for name in self.file_names()? {
            let file = format!("{FOLDER}/{name}");
            let text = fs::read(self.root.join(&file))
                .map_err(Failure::during(format!("Cannot read {file}")))?;
            let tables = created_tables(&String::from_utf8_lossy(&text)).map_err(|error| {
                Failure::refused(format!(
                    "The table {table} may be in {file}, but orbel cannot read this file: \
                     {error}. Nothing was written. Correct it, then try again."
                ))
            })?;

            if tables.iter().any(|name| name.eq_ignore_ascii_case(table)) {
                return Ok(Some(file));
            }
        }

        Ok(None)
    }

    pub(super) fn write(&self, table: &str, text: &str) -> Result<String, Failure> {
        self.refuse_a_folder_that_orbel_cannot_change()?;

        let file = format!("{FOLDER}/{}_create_{table}.sql", now());
        Folder::new(self.root).write(&file, text)?;

        Ok(file)
    }

    fn refuse_a_folder_that_orbel_cannot_change(&self) -> Result<(), Failure> {
        if Folder::new(self.root).may_lead_outside(FOLDER) {
            return Err(Failure::refused(format!(
                "{FOLDER} is a link, so it stays as it is."
            )));
        }

        let folder = self.root.join(FOLDER);

        FOLDERS_FOR_ONE_DATABASE
            .iter()
            .find(|name| folder.join(name).is_dir())
            .map_or(Ok(()), |name| {
                Err(Failure::refused(format!(
                    "The migrations of this project are in {FOLDER}/{name}, where orbel add \
                     cannot write yet. Nothing was written."
                )))
            })
    }

    fn file_names(&self) -> Result<Vec<String>, Failure> {
        let failure = || Failure::during(format!("Cannot read {FOLDER}"));
        let entries = match fs::read_dir(self.root.join(FOLDER)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(failure())?,
        };
        let mut names = Vec::new();

        for entry in entries {
            let entry = entry.map_err(failure())?;
            let path = entry.path();
            let is_sql = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("sql"));

            if is_sql && path.is_file() {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }

        Ok(names)
    }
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
