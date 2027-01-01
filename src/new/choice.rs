use crate::docker::service::Service;
use crate::failure::Failure;

/// What a person writes after an option.
pub(super) trait Choice: Copy + Eq + 'static {
    const OPTION: &str;
    const ALL: &[Self];

    fn word(self) -> &'static str;
}

pub(super) fn parse<C: Choice>(word: &str) -> Result<C, Failure> {
    C::ALL
        .iter()
        .copied()
        .find(|choice| choice.word() == word)
        .ok_or_else(|| {
            Failure::WrongUsage(format!(
                "\"{word}\" does not go with {}. Write one of these words: {}.",
                C::OPTION,
                words::<C>()
            ))
        })
}

pub(super) fn words<C: Choice>() -> String {
    let words: Vec<_> = C::ALL.iter().map(|choice| choice.word()).collect();

    words.join(", ")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Language {
    Php,
}

impl Choice for Language {
    const OPTION: &str = "--language";
    const ALL: &[Self] = &[Self::Php];

    fn word(self) -> &'static str {
        match self {
            Self::Php => "php",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Database {
    Sqlite,
    Postgresql,
    Mysql,
}

impl Database {
    /// SQLite is a file, so nothing runs for it.
    pub(super) fn service(self) -> Option<Service> {
        match self {
            Self::Sqlite => None,
            Self::Postgresql => Some(Service::Postgresql),
            Self::Mysql => Some(Service::Mysql),
        }
    }
}

impl Choice for Database {
    const OPTION: &str = "--database";
    const ALL: &[Self] = &[Self::Sqlite, Self::Postgresql, Self::Mysql];

    fn word(self) -> &'static str {
        self.service().map_or("sqlite", Service::name)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Addition {
    Redis,
    Memcached,
    Auth,
}

impl Addition {
    pub(super) fn service(self) -> Option<Service> {
        match self {
            Self::Redis => Some(Service::Redis),
            Self::Memcached => Some(Service::Memcached),
            Self::Auth => None,
        }
    }
}

impl Choice for Addition {
    const OPTION: &str = "--with";
    const ALL: &[Self] = &[Self::Redis, Self::Memcached, Self::Auth];

    fn word(self) -> &'static str {
        self.service().map_or("auth", Service::name)
    }
}
