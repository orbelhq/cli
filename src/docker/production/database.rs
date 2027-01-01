use crate::docker::service::Service;
use crate::settings::Setting;

/// A project in SQLite has PostgreSQL on its server.
#[derive(Clone, Copy)]
pub(super) enum Database {
    Postgresql,
    Mysql,
}

impl Database {
    pub(super) fn among(services: &[Service]) -> Self {
        if services.contains(&Service::Mysql) {
            Self::Mysql
        } else {
            Self::Postgresql
        }
    }

    pub(super) fn service(self) -> Service {
        match self {
            Self::Postgresql => Service::Postgresql,
            Self::Mysql => Service::Mysql,
        }
    }

    pub(super) fn host(self) -> &'static str {
        match self {
            Self::Postgresql => "postgresql:5432",
            Self::Mysql => "mysql:3306",
        }
    }

    pub(super) fn address(self, account: &str, password: &str) -> Setting {
        let scheme = self.service().name();
        let address = format!("{scheme}://{account}:{password}@{}/app", self.host());

        Setting::new("DATABASE_URL", address)
    }

    /// What the image reads the first time, with the password of an account that no program uses.
    pub(super) fn first_settings(self, administrator: String) -> Vec<Setting> {
        match self {
            Self::Postgresql => vec![
                Setting::new("POSTGRES_DB", "app"),
                Setting::new("POSTGRES_PASSWORD", administrator),
            ],
            Self::Mysql => vec![
                Setting::new("MYSQL_DATABASE", "app"),
                Setting::new("MYSQL_ROOT_HOST", "localhost"),
                Setting::new("MYSQL_ROOT_PASSWORD", administrator),
            ],
        }
    }

    pub(super) fn accounts(self) -> &'static str {
        match self {
            Self::Postgresql => include_str!("files/postgresql-accounts"),
            Self::Mysql => include_str!("files/mysql-accounts"),
        }
    }

    pub(super) fn tools(self) -> &'static str {
        match self {
            Self::Postgresql => include_str!("files/postgresql-tools"),
            Self::Mysql => include_str!("files/mysql-tools"),
        }
    }
}
