//! The languages Orbel projects are written in. Supporting a new language is one entry in `LANGUAGES`,
//! following the contract in `LANGUAGES.md`.

use std::path::Path;
use std::process::Command;

use crate::database::{self, Database};
use crate::runtime::{self, Runtime};

pub struct Language {
    /// The value of `--lang`.
    pub name: &'static str,
    /// The file, relative to the project folder, that marks a project in this language.
    pub marker: &'static str,
    /// The Git repository of the skeleton, which holds its examples.
    pub skeleton: &'static str,
    /// The oldest version of the language to check before the creation, when `create` does not refuse an older one.
    pub runtime: Option<&'static Runtime>,
    /// The command that creates a project in the folder `{name}`; without one, the project is a clone of the skeleton.
    pub create: Option<&'static [&'static str]>,
    /// The command that runs the project's CLI of the folder `{root}`, before the user's arguments.
    pub run: &'static [&'static str],
    /// Whether `run` starts in `{root}`, for a program with no option that names the folder of the project.
    pub run_at_root: bool,
    /// The commands that make a new project ready, run in its folder once it holds only what a project needs.
    pub setup: Commands,
    /// The commands that the example `layered` needs, after `setup`.
    pub layered_setup: Commands,
    /// The database servers of `--db`.
    pub databases: &'static [Database],
    /// The command that starts a new project, shown once it is created.
    pub start: &'static str,
}

/// Commands to run in order, each one a program and its arguments.
pub type Commands = &'static [&'static [&'static str]];

/// Composer and npm are batch files on Windows.
pub const COMPOSER: &str = if cfg!(windows) { "composer.bat" } else { "composer" };
pub const NPM: &str = if cfg!(windows) { "npm.cmd" } else { "npm" };

/// The first entry whose marker is in a folder gives its language.
pub const LANGUAGES: &[Language] = &[
    Language {
        name: "kotlin",
        // Before PHP: a project in Kotlin also holds a file `orbel`, a script of `sh`.
        marker: "src/main/kotlin/Main.kt",
        skeleton: "https://github.com/orbelhq/kotlin",
        runtime: None,
        create: None,
        run: &["sh", "{root}/orbel"],
        run_at_root: false,
        setup: &[],
        layered_setup: &[],
        databases: database::KOTLIN,
        start: "orbel serve",
    },
    Language {
        name: "php",
        marker: "orbel",
        skeleton: "https://github.com/orbelhq/php",
        runtime: Some(&runtime::PHP),
        create: Some(&[COMPOSER, "create-project", "orbel/php", "{name}"]),
        run: &["php", "{root}/orbel"],
        run_at_root: false,
        setup: &[],
        layered_setup: &[],
        databases: database::PHP,
        start: "orbel up",
    },
    Language {
        name: "go",
        marker: "cmd/orbel/main.go",
        skeleton: "https://github.com/orbelhq/go",
        runtime: None,
        create: None,
        run: &["go", "-C", "{root}", "run", "./cmd/orbel"],
        run_at_root: false,
        setup: &[],
        layered_setup: &[],
        databases: database::GO,
        start: "orbel serve",
    },
    Language {
        name: "node",
        marker: "src/orbel.ts",
        skeleton: "https://github.com/orbelhq/node",
        runtime: None,
        create: None,
        run: &["node", "--env-file-if-exists=.env", "src/orbel.ts"],
        run_at_root: true,
        // The installation sets the Git hooks of the project, and its checks read the files that Git knows.
        setup: &[&["git", "init", "--quiet"], &[NPM, "install"]],
        layered_setup: &[],
        databases: database::NODE,
        start: "orbel serve",
    },
    Language {
        name: "rust",
        marker: "src/bin/orbel.rs",
        skeleton: "https://github.com/orbelhq/rust",
        runtime: None,
        create: None,
        run: &[
            "cargo",
            "run",
            "--quiet",
            "--manifest-path",
            "{root}/Cargo.toml",
            "--bin",
            "orbel",
            "--",
        ],
        run_at_root: false,
        setup: &[],
        // The orders give their own ids, and the text of their errors.
        layered_setup: &[&["cargo", "add", "--quiet", "uuid", "thiserror", "--features", "uuid/v4"]],
        databases: database::RUST,
        start: "orbel serve",
    },
];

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
