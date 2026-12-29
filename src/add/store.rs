use super::migrations::{Migrations, NewMigration};
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::settings::{value_of, with_setting};

const EXAMPLE: &str = ".env.example";
const LOCAL: &str = ".env";

pub(super) const IDEMPOTENCY: StoredFeature = StoredFeature {
    setting: "IDEMPOTENCY_STORE",
    table: "idempotency_keys",
};
pub(super) const CACHE: StoredFeature = StoredFeature {
    setting: "CACHE_STORE",
    table: "cache",
};

/// A part of the core that works only once the project says where it keeps its data.
pub(super) struct StoredFeature {
    setting: &'static str,
    table: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Store {
    Database,
    Redis,
}

impl Store {
    fn name(self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::Redis => "redis",
        }
    }
}

impl StoredFeature {
    /// The setting comes first: without its table, the same command finishes the work.
    pub(super) fn turn_on(&self, project: &Project, store: Store) -> Result<String, Failure> {
        let files = SettingFiles::read(project)?;
        files.refuse_another_value(self.setting, store.name())?;

        let is_chosen = files.example_says(self.setting);
        let migration = match store {
            Store::Database => self.missing_migration(project, is_chosen)?,
            Store::Redis => None,
        };

        if is_chosen && migration.is_none() {
            return Err(already_says(EXAMPLE, self.setting, store.name()));
        }

        let mut answer = String::new();

        if !is_chosen {
            answer += &files.add(self.setting, store.name())?;
        }
        if let Some(migration) = migration {
            answer += &migration.write()?;
        }
        if store == Store::Redis && files.miss("REDIS_URL")? {
            answer += "REDIS_URL is missing. To run Redis in Docker: orbel docker add redis\n";
        }

        Ok(answer)
    }

    fn missing_migration<'project>(
        &self,
        project: &'project Project,
        is_chosen: bool,
    ) -> Result<Option<NewMigration<'project>>, Failure> {
        let migrations = Migrations::new(project);

        match migrations.file_that_creates(self.table)? {
            None => migrations.prepare(self.table).map(Some),
            Some(_) if is_chosen => Ok(None),
            Some(file) => Err(Failure::refused(format!(
                "The table {} is already in {file}, so nothing was written. To use this table, \
                 write {}=database in {EXAMPLE}.",
                self.table, self.setting
            ))),
        }
    }
}

/// `orbel start` copies to `.env` the settings of the example that it does not have.
struct SettingFiles<'project> {
    project: &'project Project,
    example: String,
    local: String,
}

impl<'project> SettingFiles<'project> {
    fn read(project: &'project Project) -> Result<Self, Failure> {
        let folder = Folder::new(&project.root);

        if folder.may_lead_outside(EXAMPLE) {
            return Err(Failure::refused(format!(
                "{EXAMPLE} is a link, so it stays as it is."
            )));
        }

        Ok(Self {
            project,
            example: folder.read(EXAMPLE)?.unwrap_or_default(),
            local: folder.read(LOCAL)?.unwrap_or_default(),
        })
    }

    fn example_says(&self, name: &str) -> bool {
        value_of(&self.example, name).is_some_and(|value| !value.is_empty())
    }

    fn refuse_another_value(&self, name: &str, expected: &str) -> Result<(), Failure> {
        let example = value_of(&self.example, name).filter(|value| !value.is_empty());

        for (file, value) in [(EXAMPLE, example), (LOCAL, value_of(&self.local, name))] {
            if let Some(value) = value.filter(|value| *value != expected) {
                return Err(already_says(file, name, value));
            }
        }

        Ok(())
    }

    fn add(&self, name: &str, value: &str) -> Result<String, Failure> {
        let text = with_setting(&self.example, name, value);
        Folder::new(&self.project.root).write(EXAMPLE, &text)?;

        Ok(format!(
            "{name}={value} is in {EXAMPLE}. orbel start copies it to {LOCAL}.\n"
        ))
    }

    fn miss(&self, name: &str) -> Result<bool, Failure> {
        let value = value_of(&self.local, name)
            .or_else(|| value_of(&self.example, name))
            .unwrap_or_default();

        Ok(value.is_empty() && self.project.settings()?.value(name).is_none())
    }
}

fn already_says(file: &str, name: &str, value: &str) -> Failure {
    Failure::refused(format!(
        "{file} already says {name}={value}, so nothing was written. To change it, edit {EXAMPLE} \
         and {LOCAL}."
    ))
}
