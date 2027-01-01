use super::setting_files::{EXAMPLE, SettingFiles, already_says};
use crate::docker::service::Service;
use crate::failure::Failure;
use crate::project::Project;
use crate::project::migrations::{Migrations, NewMigration};
use crate::settings::Setting;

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
            answer += &files.add(&Setting::new(self.setting, store.name()))?;
        }
        if let Some(migration) = migration {
            migration.write()?;
            answer += &migration.answer();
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
