//! An Orbel project is a folder that holds the CLI of its framework version: `orbel` in PHP.

use std::path::{Path, PathBuf};

use crate::language::{self, Language};
use crate::output::Output;
use crate::FAILURE;

/// The closest project folder, from `start` up, and its language.
pub fn find(start: &Path) -> Option<(PathBuf, &'static Language)> {
    start
        .ancestors()
        .find_map(|folder| language::of(folder).map(|language| (folder.to_path_buf(), language)))
}

/// Runs the project's CLI with `args` from the current folder and returns its exit code.
pub fn forward(root: &Path, language: &Language, args: &[String], output: &Output) -> u8 {
    let Some(mut command) = language::command(language.run, "{root}", &root.display().to_string()) else {
        return FAILURE;
    };

    match command.args(args).status() {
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
