use std::collections::BTreeSet;
use std::io::{self, IsTerminal, Write};
use std::path::Path;

use crate::failure::Failure;
use crate::settings::parse_setting;

/// A link whose target is missing would create a file there.
pub(super) fn leaves_the_project(file: &Path, root: &Path) -> Result<bool, Failure> {
    if !file.is_symlink() {
        return Ok(false);
    }

    let root = root
        .canonicalize()
        .map_err(Failure::during("Cannot read the folder of the project"))?;

    Ok(!file
        .canonicalize()
        .is_ok_and(|target| target.starts_with(root)))
}

/// What a person has to write in the file that `.env` leads to.
pub(super) struct MissingLines<'text>(BTreeSet<(&'text str, &'text str)>);

impl<'text> MissingLines<'text> {
    pub(super) fn new(current: Option<&'text str>, completed: &'text str) -> Self {
        let settings = |text: &'text str| text.lines().filter_map(parse_setting).collect();
        let written: BTreeSet<_> = settings(current.unwrap_or_default());
        let expected: BTreeSet<_> = settings(completed);

        Self(expected.difference(&written).copied().collect())
    }

    /// The values are secrets, so only a terminal receives them.
    pub(super) fn show(&self) -> Result<(), Failure> {
        let mut terminal = io::stderr();

        if terminal.is_terminal() {
            for (name, value) in &self.0 {
                writeln!(terminal, "{name}={value}")
                    .map_err(Failure::during("Cannot show the missing lines"))?;
            }
        }

        Ok(())
    }

    /// The log keeps it, so it only gives the names.
    pub(super) fn failure(&self) -> Failure {
        let names: Vec<_> = self.0.iter().map(|(name, _)| *name).collect();

        Failure::refused(format!(
            ".env is a link to a file that is not in the project, so orbel does not write in it. \
             Add these lines yourself, as orbel start shows them in a terminal: {}.",
            names.join(", ")
        ))
    }
}
