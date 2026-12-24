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
    /// The command that runs the project's CLI of the folder `{root}`, before the user's arguments.
    pub run: &'static [&'static str],
    /// Whether `run` starts in `{root}`, for a program with no option that names the folder of the project.
    pub run_at_root: bool,
    /// Whether `create` clones the skeleton with Git: its history and its examples are then removed.
    pub cloned: bool,
    /// The commands that make a new project ready, run in its folder once it holds only what a project needs.
    pub setup: &'static [&'static [&'static str]],
    /// The command that starts a new project, shown once it is created.
    pub start: &'static str,
}

/// Composer and npm are batch files on Windows.
const COMPOSER: &str = if cfg!(windows) { "composer.bat" } else { "composer" };
const NPM: &str = if cfg!(windows) { "npm.cmd" } else { "npm" };

/// The first entry whose marker is in a folder gives its language.
pub const LANGUAGES: &[Language] = &[
    Language {
        name: "kotlin",
        // Before PHP: a project in Kotlin also holds a file `orbel`, a script of `sh`.
        marker: "src/main/kotlin/Main.kt",
        create: &[
            "git",
            "clone",
            "--quiet",
            "--depth",
            "1",
            "https://github.com/orbelhq/kotlin",
            "{name}",
        ],
        run: &["sh", "{root}/orbel"],
        run_at_root: false,
        cloned: true,
        setup: &[],
        start: "orbel serve",
    },
    Language {
        name: "php",
        marker: "orbel",
        create: &[COMPOSER, "create-project", "orbel/php", "{name}"],
        run: &["php", "{root}/orbel"],
        run_at_root: false,
        cloned: false,
        setup: &[],
        start: "orbel up",
    },
    Language {
        name: "go",
        marker: "cmd/orbel/main.go",
        create: &[
            "git",
            "clone",
            "--quiet",
            "--depth",
            "1",
            "https://github.com/orbelhq/go",
            "{name}",
        ],
        run: &["go", "-C", "{root}", "run", "./cmd/orbel"],
        run_at_root: false,
        cloned: true,
        setup: &[],
        start: "orbel serve",
    },
    Language {
        name: "node",
        marker: "src/orbel.ts",
        create: &[
            "git",
            "clone",
            "--quiet",
            "--depth",
            "1",
            "https://github.com/orbelhq/node",
            "{name}",
        ],
        run: &["node", "--env-file-if-exists=.env", "src/orbel.ts"],
        run_at_root: true,
        cloned: true,
        // The installation sets the Git hooks of the project, and its checks read the files that Git knows.
        setup: &[&["git", "init", "--quiet"], &[NPM, "install"]],
        start: "orbel serve",
    },
    Language {
        name: "rust",
        marker: "src/bin/orbel.rs",
        create: &[
            "git",
            "clone",
            "--quiet",
            "--depth",
            "1",
            "https://github.com/orbelhq/rust",
            "{name}",
        ],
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
        cloned: true,
        setup: &[],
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
