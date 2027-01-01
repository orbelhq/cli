use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::failure::Failure;
use crate::project::Project;
use crate::watchdog;

const TIME_TO_STOP: Duration = Duration::from_secs(10);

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
    let mut composer = Command::new("composer");
    composer.args(words).current_dir(folder);
    let composer = watchdog::Program {
        command: composer,
        time_to_stop: TIME_TO_STOP,
        failure: start_failure,
    };
    let status = watchdog::run(composer, is_interrupted)?;

    Ok(status.is_some_and(|status| status.success()))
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
