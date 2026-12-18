//! An Orbel project is a folder that holds the `orbel` script of its framework version.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::output::Output;
use crate::FAILURE;

/// The closest folder, from `start` up, that holds an `orbel` file.
pub fn find(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|folder| folder.join("orbel").is_file())
        .map(Path::to_path_buf)
}

/// Runs `php <root>/orbel <args>` from the current folder and returns its exit code.
pub fn forward(root: &Path, args: &[String], output: &Output) -> u8 {
    match Command::new("php").arg(root.join("orbel")).args(args).status() {
        Ok(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(FAILURE),
        Err(_) => output.error(
            "PHP is not installed: install PHP 8.2 or later to run this project",
            FAILURE,
        ),
    }
}
