use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs, io};

use crate::failure::Failure;

pub(crate) struct Setting {
    pub(crate) name: &'static str,
    pub(crate) value: String,
}

impl Setting {
    pub(crate) fn new(name: &'static str, value: impl Into<String>) -> Self {
        Self {
            name,
            value: value.into(),
        }
    }
}

/// As a person writes them in `.env`.
pub(crate) fn lines_of(settings: &[Setting]) -> String {
    let lines: Vec<_> = settings
        .iter()
        .map(|Setting { name, value }| format!("{name}={value}"))
        .collect();

    lines.join("\n")
}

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

/// As for the program, an empty line does not hide another one.
pub(crate) fn value_of<'text>(text: &'text str, name: &str) -> Option<&'text str> {
    text.lines()
        .filter_map(parse_setting)
        .filter(|(found, _)| *found == name)
        .max_by_key(|(_, value)| !value.is_empty())
        .map(|(_, value)| value)
}

/// The other lines stay as they are, with their own ends.
pub(crate) fn with_setting(text: &str, name: &str, value: &str) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("{name}={value}{end}");
    let mut lines: Vec<_> = text
        .split_inclusive('\n')
        .map(|old| match parse_setting(old) {
            Some((found, _)) if found == name => line.as_str(),
            _ => old,
        })
        .collect();

    if value_of(text, name).is_none() {
        let is_last_line_open = !text.is_empty() && !text.ends_with('\n');
        lines.extend(is_last_line_open.then_some(end));
        lines.push(&line);
    }

    lines.concat()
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

    #[test]
    fn a_setting_is_written_without_changing_the_end_of_the_other_lines() {
        for (before, after) in [
            ("A=1\r\nB=\r\n", "A=1\r\nB=2\r\n"),
            ("A=1\r\n", "A=1\r\nB=2\r\n"),
            ("A=1\n", "A=1\nB=2\n"),
            ("A=1", "A=1\nB=2\n"),
            ("", "B=2\n"),
        ] {
            assert_eq!(with_setting(before, "B", "2"), after);
        }
    }
}
