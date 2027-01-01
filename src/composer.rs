use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::failure::Failure;
use crate::program;
use crate::project::Project;
use crate::watchdog::{self, Program, answer};

const TIME_TO_STOP: Duration = Duration::from_secs(10);
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// `#!/usr/bin/env php`
const LONGEST_FIRST_LINE: u64 = 200;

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
    let path = installed()?;
    let mut program = if is_written_in_php(&path)? {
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

/// The first of the `PATH`, as a terminal finds it.
fn installed() -> Result<PathBuf, Failure> {
    let folders = env::var_os("PATH").unwrap_or_default();

    env::split_paths(&folders)
        .map(|folder| folder.join("composer"))
        .find(|path| is_executable(path))
        .ok_or_else(|| {
            Failure::refused(
                "Composer is missing. Install it from https://getcomposer.org/download/, then \
                 try again.",
            )
        })
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

fn is_written_in_php(composer: &Path) -> Result<bool, Failure> {
    let failure = || Failure::during(format!("Cannot read {}", composer.display()));
    let file = File::open(composer).map_err(failure())?;
    let mut first_line = Vec::new();
    BufReader::new(file.take(LONGEST_FIRST_LINE))
        .read_until(b'\n', &mut first_line)
        .map_err(failure())?;

    Ok(String::from_utf8_lossy(&first_line).contains("php"))
}
