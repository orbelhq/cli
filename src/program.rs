use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::failure::Failure;
use crate::project::{KERNEL, Project};

const TOOL: &str = "frankenphp";

pub(crate) fn asked(project: &Project, words: &[OsString]) -> Result<Command, Failure> {
    let mut command = php(project, &format!("vendor/{KERNEL}/bin/console.php"), words);
    command.envs(project.settings()?.to_give());

    Ok(command)
}

/// Tests never receive the settings of `.env`.
pub(crate) fn tests(project: &Project, words: &[OsString]) -> Command {
    php(project, "vendor/bin/phpunit", words)
}

fn php(project: &Project, script: &str, words: &[OsString]) -> Command {
    let mut command = Command::new(TOOL);
    command
        .args(["php-cli", script])
        .args(words)
        .current_dir(&project.root);

    command
}

/// The program replaces this process, so it owns the terminal, the signals and the exit code.
pub(crate) fn hand_over(mut command: Command) -> Failure {
    not_started(&command.exec())
}

pub(crate) fn not_started(error: &io::Error) -> Failure {
    if error.kind() == ErrorKind::NotFound {
        return Failure::refused(
            "FrankenPHP is missing. This project needs version 1.14 or later, with PHP 8.5 or later. Find it at \
             https://github.com/php/frankenphp/releases, name it frankenphp, and put it in a folder of your PATH.",
        );
    }

    Failure::refused(format!("Cannot start {TOOL}: {error}"))
}
