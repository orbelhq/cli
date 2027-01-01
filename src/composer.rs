mod executable;

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::failure::Failure;
use crate::program;
use crate::project::Project;
use crate::watchdog::{self, Program, answer};

const TIME_TO_STOP: Duration = Duration::from_secs(10);
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// The versions of Orbel that this command knows, betas included.
pub(crate) const VERSIONS_OF_ORBEL: &str = "^4.0@beta";

/// A package of Orbel, as Composer reads it in `composer require`.
pub(crate) fn package_of_orbel(name: &str) -> String {
    format!("{name}:{VERSIONS_OF_ORBEL}")
}

pub(crate) fn require(project: &Project, package: &str) -> Result<(), Failure> {
    run(
        &project.root,
        &["require", "--no-interaction", &package_of_orbel(package)],
        || false,
    )?
    .then_some(())
    .ok_or_else(|| {
        Failure::refused(format!(
            "Composer did not install {package}, so nothing was written. Correct what it says \
                 above, then try again."
        ))
    })
}

/// The person follows what Composer says. True when it succeeds.
pub(crate) fn run(
    folder: &Path,
    words: &[&str],
    is_interrupted: impl Fn() -> bool,
) -> Result<bool, Failure> {
    let status = watchdog::run(composer(folder, words)?, is_interrupted)?;

    Ok(status.is_some_and(|status| status.success()))
}

/// What Composer answers for this command. Its exit code says nothing here: the same one means
/// that a package is vulnerable, and that Composer failed.
pub(crate) fn answer(folder: &Path, words: &[&str]) -> Result<Option<String>, Failure> {
    let mut composer = composer(folder, words)?;
    composer.command.stderr(Stdio::null());

    Ok(answer::read(composer, LONGEST_WAIT, || false)?.map(|answer| answer.text))
}

/// Composer checks the version and the extensions of the PHP that runs it, so it is the one of the
/// server. Some tools install a script of the terminal in its place, which PHP cannot run.
fn composer(folder: &Path, words: &[&str]) -> Result<Program, Failure> {
    let path = executable::find()?;
    let mut program = if executable::is_written_in_php(&path)? {
        Program {
            command: program::script(&path),
            time_to_stop: TIME_TO_STOP,
            failure: program::start_failure,
        }
    } else {
        Program {
            command: Command::new(path),
            time_to_stop: TIME_TO_STOP,
            failure: |error| Failure::refused(format!("Cannot start composer: {error}")),
        }
    };
    program
        .command
        .args(words)
        .current_dir(folder)
        // With it, Composer would leave the files of this folder for others.
        .env_remove("COMPOSER");

    Ok(program)
}

/// A line for the person to copy. With the PHP of their computer, Composer could refuse.
pub(crate) fn command_line(words: &str) -> String {
    match executable::find() {
        Ok(path) if executable::is_written_in_php(&path).unwrap_or(false) => {
            format!("{} {words}", program::script_line(&path))
        }
        _ => format!("composer {words}"),
    }
}
