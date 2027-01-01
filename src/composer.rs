use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::failure::Failure;
use crate::project::Project;
use crate::watchdog::{self, Program, answer};

const TIME_TO_STOP: Duration = Duration::from_secs(10);
const LONGEST_WAIT: Duration = Duration::from_secs(60);

pub(crate) fn require(project: &Project, package: &str) -> Result<(), Failure> {
    run(
        &project.root,
        &["require", "--no-interaction", package],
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
    let status = watchdog::run(composer(folder, words), is_interrupted)?;

    Ok(status.is_some_and(|status| status.success()))
}

/// What Composer answers for this command. Its exit code says nothing here: the same one means
/// that a package is vulnerable, and that Composer failed.
pub(crate) fn answer(folder: &Path, words: &[&str]) -> Result<Option<String>, Failure> {
    let mut composer = composer(folder, words);
    composer.command.stderr(Stdio::null());

    Ok(answer::read(composer, LONGEST_WAIT, || false)?.map(|answer| answer.text))
}

fn composer(folder: &Path, words: &[&str]) -> Program {
    let mut command = Command::new("composer");
    command
        .args(words)
        .current_dir(folder)
        // With it, Composer would leave the files of this folder for others.
        .env_remove("COMPOSER");

    Program {
        command,
        time_to_stop: TIME_TO_STOP,
        failure: start_failure,
    }
}

fn start_failure(error: &io::Error) -> Failure {
    if error.kind() == ErrorKind::NotFound {
        return Failure::refused(
            "Composer is missing. Install it from https://getcomposer.org/download/, then try \
             again.",
        );
    }

    Failure::refused(format!("Cannot start composer: {error}"))
}
