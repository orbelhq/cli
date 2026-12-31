use std::collections::BTreeMap;
use std::fmt::Write;

use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::file::checksum;

const LOCK_PATH: &str = ".agents/orbel.lock";

/// The checksum of each text, as Orbel wrote it.
#[derive(Default)]
pub(super) struct LockFile {
    checksums: BTreeMap<String, String>,
}

impl LockFile {
    pub(super) fn read(folder: &Folder<'_>) -> Result<Self, Failure> {
        if folder.may_lead_outside(LOCK_PATH) {
            return Err(Failure::refused(format!(
                "{LOCK_PATH} is behind a link, which could lead out of the project. Put a real \
                 folder there, then run: \
                 orbel ai sync"
            )));
        }

        let checksums = folder
            .read(LOCK_PATH)?
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once("  "))
            .map(|(checksum, name)| (name.to_owned(), checksum.to_owned()))
            .collect();

        Ok(Self { checksums })
    }

    pub(super) fn write(&self, folder: &Folder<'_>) -> Result<(), Failure> {
        let mut text = String::new();

        for (name, checksum) in &self.checksums {
            writeln!(text, "{checksum}  {name}")
                .map_err(Failure::during("Cannot list the files"))?;
        }

        if folder.read(LOCK_PATH)?.as_ref() == Some(&text) {
            return Ok(());
        }

        folder.write(LOCK_PATH, &text)
    }

    pub(super) fn record(&mut self, name: &str, text: &str) {
        self.checksums
            .insert(name.to_owned(), checksum(text.as_bytes()));
    }

    /// A person may undo their change: the old checksum then recognizes the file.
    pub(super) fn keep_checksum_of(&mut self, name: &str, old: &Self) {
        if let Some(checksum) = old.checksums.get(name) {
            self.checksums.insert(name.to_owned(), checksum.clone());
        }
    }

    pub(super) fn is_unchanged(&self, name: &str, text: &str) -> bool {
        self.checksums.get(name) == Some(&checksum(text.as_bytes()))
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.checksums.keys().map(String::as_str)
    }
}
