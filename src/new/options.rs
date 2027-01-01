use std::borrow::Cow;
use std::ffi::OsString;

use super::choice::{self, Addition, Choice, Database, Language};
use super::project_name::ProjectName;
use crate::docker::service::Service;
use crate::failure::Failure;
use crate::terminal;

const USAGE: &str = "\
Write one of these lines:
orbel new shop --language php
orbel new shop --language php --database postgresql --with redis,auth
orbel new shop --language php --database postgresql --with redis,auth --docker";

/// What follows `orbel new`.
pub(super) struct Options {
    pub(super) name: ProjectName,
    pub(super) language: Language,
    pub(super) services: Vec<Service>,
    pub(super) uses_docker: bool,
    pub(super) has_users: bool,
}

impl Options {
    pub(super) fn parse(words: &[OsString]) -> Result<Self, Failure> {
        let words: Vec<_> = words.iter().map(|word| word.to_string_lossy()).collect();
        let (name, words) = words.split_first().ok_or_else(wrong_usage)?;
        let values = Values::read(words).ok_or_else(wrong_usage)?;

        let name = ProjectName::parse(name)?;
        let additions = values.additions()?;
        let services = services_of(values.database()?, &additions);

        if values.uses_docker && services.is_empty() {
            return Err(Failure::WrongUsage(
                "--docker has nothing to run. Add --database postgresql, --database mysql, --with \
                 redis or --with memcached."
                    .to_owned(),
            ));
        }

        // Last, because nobody answers a question for a line that is refused.
        let language = values
            .language
            .map_or_else(|| ask_language(&name), choice::parse)?;

        Ok(Self {
            name,
            language,
            services,
            uses_docker: values.uses_docker,
            has_users: additions.contains(&Addition::Auth),
        })
    }
}

/// The words as they are written, each option once at most.
#[derive(Default)]
struct Values<'words> {
    language: Option<&'words str>,
    database: Option<&'words str>,
    additions: Option<&'words str>,
    uses_docker: bool,
}

impl<'words> Values<'words> {
    fn read(words: &'words [Cow<'_, str>]) -> Option<Self> {
        let mut values = Self::default();
        let mut words = words.iter();

        while let Some(name) = words.next() {
            let option = match name.as_ref() {
                "--docker" if !values.uses_docker => {
                    values.uses_docker = true;
                    continue;
                }
                Language::OPTION => &mut values.language,
                Database::OPTION => &mut values.database,
                Addition::OPTION => &mut values.additions,
                _ => return None,
            };

            if option.replace(words.next()?).is_some() {
                return None;
            }
        }

        Some(values)
    }

    fn database(&self) -> Result<Database, Failure> {
        self.database.map_or(Ok(Database::Sqlite), choice::parse)
    }

    fn additions(&self) -> Result<Vec<Addition>, Failure> {
        self.additions
            .into_iter()
            .flat_map(|names| names.split(','))
            .map(choice::parse)
            .collect()
    }
}

/// The database first. Each service comes once, even when a word is written twice.
fn services_of(database: Database, additions: &[Addition]) -> Vec<Service> {
    let mut services: Vec<_> = database.service().into_iter().collect();

    for service in additions.iter().filter_map(|addition| addition.service()) {
        if !services.contains(&service) {
            services.push(service);
        }
    }

    services
}

fn ask_language(name: &ProjectName) -> Result<Language, Failure> {
    let words = choice::words::<Language>();
    let answer = terminal::ask(&format!("Which language? Write one of these: {words}: "))?
        .ok_or_else(|| {
            Failure::WrongUsage(format!(
                "Say which language, like: orbel new {name} --language php"
            ))
        })?;

    choice::parse(&answer)
}

fn wrong_usage() -> Failure {
    Failure::WrongUsage(USAGE.to_owned())
}
