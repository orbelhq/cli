use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::failure::Failure;
use crate::project::{KERNEL, Project};

const FRANKENPHP: &str = "frankenphp";

pub(crate) fn kernel_command(
    project: &Project,
    arguments: &[OsString],
) -> Result<Command, Failure> {
    let mut command = php(
        project,
        &format!("vendor/{KERNEL}/bin/console.php"),
        arguments,
    );
    command.envs(project.settings()?.missing_from_the_environment());

    Ok(command)
}

/// Tests never receive the settings of `.env`.
pub(crate) fn phpunit(project: &Project, arguments: &[OsString]) -> Command {
    php(project, "vendor/bin/phpunit", arguments)
}

fn php(project: &Project, script: &str, arguments: &[OsString]) -> Command {
    let mut command = Command::new(FRANKENPHP);
    command
        .args(["php-cli", script])
        .args(arguments)
        .current_dir(&project.root);

    command
}

/// The program replaces this process, so it owns the terminal, the signals and the exit code.
pub(crate) fn replace_process(mut command: Command) -> Failure {
    start_failure(&command.exec())
}

pub(crate) fn start_failure(error: &io::Error) -> Failure {
    if error.kind() == ErrorKind::NotFound {
        return Failure::refused(
            "FrankenPHP is missing. This project needs version 1.14 or later, with PHP 8.5 or \
             later. Find it at \
             https://github.com/php/frankenphp/releases, name it frankenphp, and put it in a \
             folder of your PATH.",
        );
    }

    Failure::refused(format!("Cannot start {FRANKENPHP}: {error}"))
}
