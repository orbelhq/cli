use std::fmt::{self, Display};

use crate::failure::Failure;

pub(super) const USERS: &str = "Users";
/// It holds the values that several domains share.
const SHARED: &str = "Shared";

/// The name of a folder of `src/`, and of a part of a namespace.
#[derive(Debug)]
pub(super) struct DomainName(String);

impl DomainName {
    pub(super) fn of_the_users() -> Self {
        Self(USERS.to_owned())
    }

    pub(super) fn parse(name: &str) -> Result<Self, Failure> {
        let is_accepted = name.starts_with(|first: char| first.is_ascii_uppercase())
            && name.bytes().all(|letter| letter.is_ascii_alphanumeric())
            && name != SHARED;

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
            assert_eq!(DomainName::parse(name).unwrap().to_string(), name);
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
            assert!(DomainName::parse(name).is_err(), "{name}");
        }
    }
}
