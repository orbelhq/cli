//! An Orbel project is a folder that holds the CLI of its framework version: `orbel` in PHP.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use crate::language::{self, Language};
use crate::output::Output;
use crate::FAILURE;

/// The closest project folder, from `start` up, and its language.
pub fn find(start: &Path) -> Option<(PathBuf, &'static Language)> {
    start
        .ancestors()
        .find_map(|folder| language::of(folder).map(|language| (folder.to_path_buf(), language)))
}

/// Runs the project's CLI with `args` and returns its exit code. On Unix, it takes the place
/// of this process and only comes back when it could not start.
pub fn forward(root: &Path, language: &Language, args: &[String], output: &Output) -> u8 {
    let Some(mut command) = language::command(language.run, "{root}", &root.display().to_string()) else {
        return FAILURE;
    };

    if language.run_at_root {
        command.current_dir(root);
    }

    match run(command.args(args)) {
        Ok(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(FAILURE),
        Err(_) => output.error(
            &format!("{} is not installed: it runs this project's commands", language.run[0]),
            FAILURE,
        ),
    }
}

/// The project's CLI becomes this process: a signal reaches it directly, and the terminal waits for its end.
#[cfg(unix)]
fn run(command: &mut Command) -> io::Result<ExitStatus> {
    use std::os::unix::process::CommandExt;

    Err(command.exec())
}

#[cfg(not(unix))]
fn run(command: &mut Command) -> io::Result<ExitStatus> {
    command.status()
}
