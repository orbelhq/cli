use std::collections::BTreeMap;
use std::fmt::Write;

use super::folder::Folder;
use crate::failure::Failure;
use crate::file::fingerprint;

const NAME: &str = ".agents/orbel.lock";

/// The fingerprint of each text of Orbel as it was written, to see later what a person changed.
#[derive(Default)]
pub(super) struct Lock {
    fingerprints: BTreeMap<String, String>,
}

impl Lock {
    pub(super) fn read(folder: &Folder<'_>) -> Result<Self, Failure> {
        if folder.may_leave(NAME) {
            return Err(Failure::refused(format!(
                "{NAME} is behind a link, which could lead out of the project. Put a real folder there, then run: \
                 orbel ai"
            )));
        }

        let fingerprints = folder
            .read(NAME)?
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once("  "))
            .map(|(fingerprint, name)| (name.to_owned(), fingerprint.to_owned()))
            .collect();

        Ok(Self { fingerprints })
    }

    pub(super) fn write(&self, folder: &Folder<'_>) -> Result<(), Failure> {
        let mut text = String::new();

        for (name, fingerprint) in &self.fingerprints {
            writeln!(text, "{fingerprint}  {name}")
                .map_err(Failure::during("Cannot list the files"))?;
        }

        if folder.read(NAME)?.as_ref() == Some(&text) {
            return Ok(());
        }

        folder.write(NAME, &text)
    }

    pub(super) fn add(&mut self, name: &str, text: &str) {
        self.fingerprints
            .insert(name.to_owned(), fingerprint(text.as_bytes()));
    }

    /// Keeps the fingerprint of a file that a person changed, to know it again if they undo their change.
    pub(super) fn keep(&mut self, name: &str, old: &Self) {
        if let Some(fingerprint) = old.fingerprints.get(name) {
            self.fingerprints
                .insert(name.to_owned(), fingerprint.clone());
        }
    }

    /// Whether this text is still the one that Orbel wrote.
    pub(super) fn knows(&self, name: &str, text: &str) -> bool {
        self.fingerprints.get(name) == Some(&fingerprint(text.as_bytes()))
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.fingerprints.keys().map(String::as_str)
    }
}
