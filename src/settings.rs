use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs, io};

use crate::failure::Failure;

/// The lines of `.env`. What the machine gives wins.
pub(crate) struct Settings {
    values: BTreeMap<String, String>,
}

impl Settings {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        Ok(Self::read_file(root, ".env")?.unwrap_or_else(|| Self::parse("")))
    }

    /// Before the first start, only the example says what the project uses.
    pub(crate) fn read_or_example(root: &Path) -> Result<Self, Failure> {
        match Self::read_file(root, ".env")? {
            Some(settings) => Ok(settings),
            None => Ok(Self::read_file(root, ".env.example")?.unwrap_or_else(|| Self::parse(""))),
        }
    }

    fn read_file(root: &Path, name: &str) -> Result<Option<Self>, Failure> {
        match fs::read_to_string(root.join(name)) {
            Ok(text) => Ok(Some(Self::parse(&text))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Failure::during(format!("Cannot read {name}"))(error)),
        }
    }

    fn parse(text: &str) -> Self {
        Self {
            values: text
                .lines()
                .filter_map(parse_setting)
                .filter(|(_, value)| !value.is_empty())
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        }
    }

    pub(crate) fn value(&self, name: &str) -> Option<String> {
        env::var(name)
            .ok()
            .or_else(|| self.values.get(name).cloned())
    }

    pub(crate) fn missing_from_the_environment(&self) -> impl Iterator<Item = (&String, &String)> {
        self.values
            .iter()
            .filter(|(name, _)| env::var_os(name).is_none())
    }
}

pub(crate) fn parse_setting(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once('=')?;
    let is_name = name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.chars().all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
        });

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
        assert_eq!(settings.values.len(), 2);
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
        assert_eq!(settings.missing_from_the_environment().count(), 0);
    }
}
