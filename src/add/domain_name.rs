use std::fmt::{self, Display};

use crate::failure::Failure;
use crate::project::shared_folder;

pub(super) const USERS: &str = "Users";

/// The name of a folder of `src/`, and of a part of a namespace.
#[derive(Debug)]
pub(super) struct DomainName(String);

impl DomainName {
    pub(super) fn of_the_users() -> Self {
        Self(USERS.to_owned())
    }

    pub(super) fn parse_option(name: Option<&str>, command: &str) -> Result<Option<Self>, Failure> {
        name.map(|name| Self::parse(name, command)).transpose()
    }

    fn parse(name: &str, command: &str) -> Result<Self, Failure> {
        if name == shared_folder::NAME {
            return Err(Failure::WrongUsage(format!(
                "{} Give another name, like: {command} --domain Members",
                shared_folder::WHAT_IT_HOLDS
            )));
        }

        let is_accepted = name.starts_with(|first: char| first.is_ascii_uppercase())
            && name.bytes().all(|letter| letter.is_ascii_alphanumeric());

        if is_accepted {
            return Ok(Self(name.to_owned()));
        }

        Err(Failure::WrongUsage(format!(
            "\"{name}\" is not the name of a domain. Write it like Users or BlogAuthors: letters \
             and digits, first a capital letter."
        )))
    }
}

impl Display for DomainName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_name_of_a_folder_of_the_project() {
        for name in ["Iam", "BlogAuthors", "Users2"] {
            assert_eq!(
                DomainName::parse(name, "orbel add auth")
                    .unwrap()
                    .to_string(),
                name
            );
        }
    }

    #[test]
    fn refuses_what_php_or_a_folder_cannot_hold() {
        for name in [
            "",
            "iam",
            "My-Users",
            "2Users",
            "../Users",
            "A/B",
            "\u{c9}quipe",
        ] {
            assert!(DomainName::parse(name, "orbel add auth").is_err(), "{name}");
        }
    }
}
