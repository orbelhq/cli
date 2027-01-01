pub(crate) mod public_address;

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::failure::Failure;
use crate::project::{KERNEL, Project};

const FRANKENPHP: &str = "frankenphp";
const USUAL_PORT: &str = "8000";
/// `PHPUnit` gives an isolated test only the values that differ from `php.ini`, so this one is not
/// the usual 1: without any option, `frankenphp` shows its help instead of running the test.
const APCU_IN_A_TERMINAL: &str = "-dapc.enable_cli=2";
/// In one piece: with PHP 8.5, `frankenphp php-cli` ignores it, but would run the value of a
/// separate `-d` as a file.
const ERRORS_APART: &str = "-ddisplay_errors=stderr";

pub(crate) fn kernel_command(
    project: &Project,
    arguments: &[OsString],
) -> Result<Command, Failure> {
    let settings = project.settings()?;
    let port = settings.value("PORT");
    let mut command = php(project);
    command
        .arg(format!("vendor/{KERNEL}/bin/console.php"))
        .args(arguments)
        .envs(settings.missing_from_the_environment())
        .envs(public_address::missing(
            project,
            port.as_deref().unwrap_or(USUAL_PORT),
        )?);

    Ok(command)
}

/// Its answer holds only the JSON: PHP usually writes its warnings there too.
pub(crate) fn summary_command(project: &Project) -> Command {
    let mut command = php(project);
    command
        .arg(ERRORS_APART)
        .arg(format!("vendor/{KERNEL}/bin/console.php"))
        .args(["routes", "--json"]);

    command
}

/// Tests never receive the settings of `.env`.
pub(crate) fn phpunit(project: &Project, arguments: &[OsString]) -> Command {
    let mut command = php(project);
    command
        .args([APCU_IN_A_TERMINAL, "vendor/bin/phpunit"])
        .args(arguments);

    command
}

/// Tests that write to the terminal, or change it, go on even when it belongs to another group.
pub(crate) fn tests_in_a_group(project: &Project) -> Command {
    let tests = phpunit(project, &[]);
    let mut command = Command::new("sh");
    command
        .args(["-c", "trap '' TTOU TTIN; exec \"$@\"", "sh"])
        .arg(tests.get_program())
        .args(tests.get_args())
        .current_dir(&project.root);

    command
}

/// A tool that Composer installed for this project, with the same PHP as its server.
pub(crate) fn tool(project: &Project, name: &str, words: &[&str]) -> Command {
    let mut command = php(project);
    command.arg(format!("vendor/bin/{name}")).args(words);

    command
}

fn php(project: &Project) -> Command {
    let mut command = php_cli();
    command.current_dir(&project.root);

    command
}

/// A program in PHP that the person installed for all projects.
pub(crate) fn script(path: &Path) -> Command {
    let mut command = php_cli();
    command.arg(path);

    command
}

/// What the person types to run it.
pub(crate) fn script_line(path: &Path) -> String {
    let path = path.display().to_string();
    let is_plain = |letter: char| letter.is_alphanumeric() || "/._-".contains(letter);
    let path = if path.chars().all(is_plain) {
        path
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    };

    format!("{FRANKENPHP} php-cli {path}")
}

fn php_cli() -> Command {
    let mut command = Command::new(FRANKENPHP);
    command.arg("php-cli");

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
