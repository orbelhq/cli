use crate::failure::Failure;
use crate::settings::Setting;

const PASSWORD: &str = "local";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Service {
    Postgresql,
    Mysql,
    Redis,
    Memcached,
}

impl Service {
    const ALL: [Self; 4] = [Self::Postgresql, Self::Mysql, Self::Redis, Self::Memcached];

    pub(crate) fn find(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.name() == name)
    }

    pub(crate) fn parse(name: &str) -> Result<Self, Failure> {
        let name = name.trim();

        Self::find(name).ok_or_else(|| {
            let names: Vec<_> = Self::ALL.into_iter().map(Self::name).collect();

            Failure::WrongUsage(format!(
                "\"{name}\" is not a Docker service. Write one of these words: {}.",
                names.join(", ")
            ))
        })
    }

    pub(super) fn from_address(address: &str) -> Option<Self> {
        match address.split_once("://")?.0 {
            "postgresql" => Some(Self::Postgresql),
            "mysql" => Some(Self::Mysql),
            "redis" => Some(Self::Redis),
            "memcached" => Some(Self::Memcached),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Postgresql => "postgresql",
            Self::Mysql => "mysql",
            Self::Redis => "redis",
            Self::Memcached => "memcached",
        }
    }

    pub(crate) fn is_database(self) -> bool {
        matches!(self, Self::Postgresql | Self::Mysql)
    }

    /// Memcached has only its memory.
    pub(super) fn keeps_data(self) -> bool {
        match self {
            Self::Postgresql | Self::Mysql | Self::Redis => true,
            Self::Memcached => false,
        }
    }

    pub(crate) fn setting_name(self) -> &'static str {
        match self {
            Self::Postgresql | Self::Mysql => "DATABASE_URL",
            Self::Redis => "REDIS_URL",
            Self::Memcached => "MEMCACHED_URL",
        }
    }

    pub(super) fn setting(self, port: u16) -> Setting {
        let address = match self {
            Self::Postgresql => format!("postgresql://app:{PASSWORD}@127.0.0.1:{port}/app"),
            Self::Mysql => format!("mysql://app:{PASSWORD}@127.0.0.1:{port}/app"),
            Self::Redis => format!("redis://127.0.0.1:{port}"),
            Self::Memcached => format!("memcached://127.0.0.1:{port}"),
        };

        Setting::new(self.setting_name(), address)
    }

    /// The service that the person installed, where it usually answers.
    pub(crate) fn usual_setting(self, database: &str) -> Setting {
        let address = match self {
            Self::Postgresql => format!("postgresql://user@localhost/{database}"),
            Self::Mysql => format!("mysql://user@localhost/{database}"),
            Self::Redis => "redis://localhost:6379".to_owned(),
            Self::Memcached => "memcached://localhost:11211".to_owned(),
        };

        Setting::new(self.setting_name(), address)
    }

    pub(super) fn client_command(self) -> String {
        match self {
            Self::Postgresql => "psql --username app app".to_owned(),
            Self::Mysql => format!("mysql --user=app --password={PASSWORD} app"),
            Self::Redis => "redis-cli".to_owned(),
            Self::Memcached => "nc 127.0.0.1 11211".to_owned(),
        }
    }

    /// The database has an account for each program, so its address is not here.
    pub(super) fn setting_on_a_server(self) -> Option<Setting> {
        let address = match self {
            Self::Postgresql | Self::Mysql => return None,
            Self::Redis => "redis://redis:6379",
            Self::Memcached => "memcached://memcached:11211",
        };

        Some(Setting::new(self.setting_name(), address))
    }

    pub(super) fn definition_on_a_server(self) -> &'static str {
        match self {
            Self::Postgresql => include_str!("production/files/postgresql.yaml"),
            Self::Mysql => include_str!("production/files/mysql.yaml"),
            Self::Redis => include_str!("production/files/redis.yaml"),
            Self::Memcached => include_str!("production/files/memcached.yaml"),
        }
    }

    pub(super) fn definition(self, port: u16) -> String {
        let template = match self {
            Self::Postgresql => include_str!("postgresql.yaml"),
            Self::Mysql => include_str!("mysql.yaml"),
            Self::Redis => include_str!("redis.yaml"),
            Self::Memcached => include_str!("memcached.yaml"),
        };

        template
            .replace("{port}", &port.to_string())
            .replace("{password}", PASSWORD)
    }
}
