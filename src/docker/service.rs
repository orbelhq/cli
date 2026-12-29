use crate::failure::Failure;

const PASSWORD: &str = "local";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Service {
    Postgresql,
    Mysql,
    Redis,
}

impl Service {
    const ALL: [Self; 3] = [Self::Postgresql, Self::Mysql, Self::Redis];

    pub(crate) fn find(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.name() == name)
    }

    pub(super) fn parse(name: &str) -> Result<Self, Failure> {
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
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Postgresql => "postgresql",
            Self::Mysql => "mysql",
            Self::Redis => "redis",
        }
    }

    pub(super) fn is_database(self) -> bool {
        matches!(self, Self::Postgresql | Self::Mysql)
    }

    pub(crate) fn setting_name(self) -> &'static str {
        match self {
            Self::Postgresql | Self::Mysql => "DATABASE_URL",
            Self::Redis => "REDIS_URL",
        }
    }

    pub(super) fn address(self, port: u16) -> String {
        match self {
            Self::Postgresql => format!("postgresql://app:{PASSWORD}@127.0.0.1:{port}/app"),
            Self::Mysql => format!("mysql://app:{PASSWORD}@127.0.0.1:{port}/app"),
            Self::Redis => format!("redis://127.0.0.1:{port}"),
        }
    }

    pub(super) fn client_command(self) -> String {
        match self {
            Self::Postgresql => "psql --username app app".to_owned(),
            Self::Mysql => format!("mysql --user=app --password={PASSWORD} app"),
            Self::Redis => "redis-cli".to_owned(),
        }
    }

    pub(super) fn definition(self, port: u16) -> String {
        let template = match self {
            Self::Postgresql => include_str!("postgresql.yaml"),
            Self::Mysql => include_str!("mysql.yaml"),
            Self::Redis => include_str!("redis.yaml"),
        };

        template
            .replace("{port}", &port.to_string())
            .replace("{password}", PASSWORD)
    }
}
