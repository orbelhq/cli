use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use crate::failure::Failure;
use crate::project::Project;
use crate::watchdog::Watchdog;

/// The person follows what Composer says.
pub(crate) fn require(project: &Project, package: &str) -> Result<(), Failure> {
    let mut watchdog = Watchdog::start()?;
    let ended = Command::new("composer")
        .args(["require", "--no-interaction", package])
        .current_dir(&project.root)
        .process_group(watchdog.group_id()?)
        .stdin(Stdio::null())
        .status();
    watchdog.kill_group()?;
    watchdog.wait()?;

    if ended.map_err(|error| start_failure(&error))?.success() {
        return Ok(());
    }

    Err(Failure::refused(format!(
        "Composer did not install {package}, so nothing was written. Correct what it says above, \
         then try again."
    )))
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
