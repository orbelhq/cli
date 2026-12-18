//! The languages Orbel projects are written in. Supporting a new language is one entry in `LANGUAGES`,
//! following the contract in `LANGUAGES.md`.

use std::path::Path;
use std::process::Command;

pub struct Language {
    /// The value of `--lang`.
    pub name: &'static str,
    /// The file, relative to the project folder, that marks a project in this language.
    pub marker: &'static str,
    /// The command that creates a project in the folder `{name}`.
    pub create: &'static [&'static str],
    /// The command that runs the project's CLI from the folder `{root}`, before the user's arguments.
    pub run: &'static [&'static str],
}

/// Composer is a batch file on Windows.
const COMPOSER: &str = if cfg!(windows) { "composer.bat" } else { "composer" };

pub const LANGUAGES: &[Language] = &[Language {
    name: "php",
    marker: "orbel",
    create: &[COMPOSER, "create-project", "orbel/php", "{name}"],
    run: &["php", "{root}/orbel"],
}];

pub fn named(name: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|language| language.name == name)
}

pub fn names() -> String {
    LANGUAGES
        .iter()
        .map(|language| language.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The language whose marker is in `folder`, if any.
pub fn of(folder: &Path) -> Option<&'static Language> {
    LANGUAGES.iter().find(|language| folder.join(language.marker).is_file())
}

/// The command, with `placeholder` replaced by `value` in each argument.
pub fn command(parts: &[&str], placeholder: &str, value: &str) -> Option<Command> {
    let (program, args) = parts.split_first()?;
    let mut command = Command::new(program);
    command.args(args.iter().map(|arg| arg.replace(placeholder, value)));

    Some(command)
}
