use std::fmt::{self, Display};

use crate::failure::Failure;

/// The folder of the project, which also names its database.
pub(super) struct ProjectName(String);

impl ProjectName {
    pub(super) fn parse(name: &str) -> Result<Self, Failure> {
        let is_accepted = name.starts_with(|first: char| first.is_ascii_alphabetic())
            && name
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'));

        is_accepted.then(|| Self(name.to_owned())).ok_or_else(|| {
            Failure::WrongUsage(format!(
                "\"{name}\" cannot name a project. Start with a letter, then write only letters, \
                 digits, - and _, like: orbel new shop --language php"
            ))
        })
    }

    /// PostgreSQL writes a name in small letters, and refuses a hyphen, when it has no quotes.
    pub(super) fn to_database(&self) -> String {
        self.0.replace('-', "_").to_ascii_lowercase()
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for ProjectName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
