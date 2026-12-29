use super::migrations::{Migrations, NewMigration};
use crate::docker::service::Service;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::settings::{value_of, with_setting};

const EXAMPLE: &str = ".env.example";
const LOCAL: &str = ".env";

pub(super) const IDEMPOTENCY: StoredFeature = StoredFeature {
    setting: "IDEMPOTENCY_STORE",
    table: "idempotency_keys",
    stores: &[Store::Database, Store::Redis],
};
pub(super) const CACHE: StoredFeature = StoredFeature {
    setting: "CACHE_STORE",
    table: "cache",
    stores: &[Store::Database, Store::Redis, Store::Memcached],
};

/// A part of the core that works only once the project says where it keeps its data.
pub(super) struct StoredFeature {
    setting: &'static str,
    table: &'static str,
    stores: &'static [Store],
}

#[derive(Clone, Copy)]
pub(super) enum Store {
    Database,
    Redis,
    Memcached,
}

impl Store {
    fn name(self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::Redis => "redis",
            Self::Memcached => "memcached",
        }
    }

    /// The name of its server, for a person and for Docker.
    fn server(self) -> Option<(&'static str, Service)> {
        match self {
            Self::Database => None,
            Self::Redis => Some(("Redis", Service::Redis)),
            Self::Memcached => Some(("Memcached", Service::Memcached)),
        }
    }
}

impl StoredFeature {
    pub(super) fn store(&self, name: &str) -> Option<Store> {
        self.stores
            .iter()
            .copied()
            .find(|store| store.name() == name)
    }

    /// The setting comes first: without its table, the same command finishes the work.
    pub(super) fn turn_on(&self, project: &Project, store: Store) -> Result<String, Failure> {
        let files = SettingFiles::read(project)?;
        files.refuse_another_value(self.setting, store.name())?;

        let is_chosen = files.example_says(self.setting);
        let migration = match store {
            Store::Database => self.missing_migration(project, is_chosen)?,
            Store::Redis | Store::Memcached => None,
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
        if let Some((server, service)) = store.server() {
            answer += &files.advice_without_address(server, service)?;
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

    fn advice_without_address(&self, server: &str, service: Service) -> Result<String, Failure> {
        let name = service.setting_name();
        let value = value_of(&self.local, name)
            .or_else(|| value_of(&self.example, name))
            .unwrap_or_default();

        if !value.is_empty() || self.project.settings()?.value(name).is_some() {
            return Ok(String::new());
        }

        Ok(format!(
            "{name} is missing. To run {server} in Docker: orbel docker add {}\n",
            service.name()
        ))
    }
}

fn already_says(file: &str, name: &str, value: &str) -> Failure {
    Failure::refused(format!(
        "{file} already says {name}={value}, so nothing was written. To change it, edit {EXAMPLE} \
         and {LOCAL}."
    ))
}
