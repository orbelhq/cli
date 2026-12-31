use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use crate::failure::Failure;
use crate::project::Project;
use crate::watchdog::Watchdog;

const POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(crate) fn require(project: &Project, package: &str) -> Result<(), Failure> {
    run(project, &["require", "--no-interaction", package], || false)?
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
    project: &Project,
    words: &[&str],
    is_interrupted: impl Fn() -> bool,
) -> Result<bool, Failure> {
    let mut watchdog = Watchdog::start()?;
    let mut composer = Command::new("composer")
        .args(words)
        .current_dir(&project.root)
        .process_group(watchdog.group_id()?)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| start_failure(&error));
    let succeeds = composer
        .as_mut()
        .map_or(Ok(false), |composer| follow(composer, is_interrupted));
    let stopped = watchdog.kill_group().and(watchdog.wait());
    composer?.wait().map_err(|error| start_failure(&error))?;
    stopped?;

    succeeds
}

fn follow(composer: &mut Child, is_interrupted: impl Fn() -> bool) -> Result<bool, Failure> {
    loop {
        match composer.try_wait() {
            Ok(None) if is_interrupted() => return Ok(false),
            Ok(None) => sleep(POLL_INTERVAL),
            Ok(Some(status)) => return Ok(status.success()),
            Err(error) => return Err(start_failure(&error)),
        }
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
