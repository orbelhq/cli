use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs, io};

use crate::failure::Failure;

/// The settings of this machine: the lines of `.env`, and what the machine gives, which wins.
pub(crate) struct Settings {
    file: BTreeMap<String, String>,
}

impl Settings {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        match fs::read_to_string(root.join(".env")) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::parse("")),
            Err(error) => Err(Failure::during("Cannot read .env")(error)),
        }
    }

    fn parse(text: &str) -> Self {
        Self {
            file: text
                .lines()
                .filter_map(setting)
                .filter(|(_, value)| !value.is_empty())
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        }
    }

    pub(crate) fn value(&self, name: &str) -> Option<String> {
        env::var(name).ok().or_else(|| self.file.get(name).cloned())
    }

    /// What a program must receive on top of what the machine already gives it.
    pub(crate) fn to_give(&self) -> impl Iterator<Item = (&String, &String)> {
        self.file
            .iter()
            .filter(|(name, _)| env::var_os(name).is_none())
    }
}

/// Reads `NAME=value`. A comment, an empty line or a name in lower case is not a setting.
pub(crate) fn setting(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once('=')?;
    let is_name = name.starts_with(|first: char| first.is_ascii_uppercase())
        && name
            .chars()
            .all(|one| one.is_ascii_uppercase() || one.is_ascii_digit() || one == '_');

    is_name.then_some((name, value.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_lines_that_are_settings() {
        let settings = Settings::parse(
            "# A=1\n\nPORT_OF_TEST=8000\nlower=no\nURL_OF_TEST=mysql://a:b@c/d?e=f \n",
        );

        assert_eq!(settings.value("PORT_OF_TEST").as_deref(), Some("8000"));
        assert_eq!(
            settings.value("URL_OF_TEST").as_deref(),
            Some("mysql://a:b@c/d?e=f")
        );
        assert_eq!(settings.file.len(), 2);
    }

    #[test]
    fn an_empty_value_is_not_set() {
        assert_eq!(
            Settings::parse("REDIS_OF_TEST=").value("REDIS_OF_TEST"),
            None
        );
    }

    #[test]
    fn what_the_machine_gives_wins() {
        let settings = Settings::parse("PATH=/from/the/file");

        assert_ne!(settings.value("PATH").as_deref(), Some("/from/the/file"));
        assert_eq!(settings.to_give().count(), 0);
    }
}
