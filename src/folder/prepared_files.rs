use std::collections::BTreeMap;
use std::fs::{DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::{fs, io, process};

use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::file;

const KEPT_FILES: &str = ".kept";

/// The files wait in a folder of their own, so a failure never leaves half of them in the project.
pub(crate) struct PreparedFiles<'project> {
    root: &'project Path,
    folder: PathBuf,
}

impl<'project> PreparedFiles<'project> {
    pub(crate) fn write(
        root: &'project Path,
        files: &BTreeMap<String, String>,
    ) -> Result<Self, Failure> {
        let folder = root.join(format!(".orbel-{}", process::id()));
        let private = DirBuilder::new().mode(0o700).create(&folder);
        private.map_err(Failure::during(format!(
            "Cannot write {}",
            folder.display()
        )))?;
        let prepared = Self { root, folder };

        let written = files
            .iter()
            .try_for_each(|(name, text)| Folder::new(&prepared.folder).write(name, text));

        match written {
            Ok(()) => Ok(prepared),
            Err(failure) => Err(prepared.delete_after(failure)),
        }
    }

    /// Only the account of the person reads these files.
    pub(crate) fn keep_secret(self, names: &[&str]) -> Result<Self, Failure> {
        let secret = names.iter().try_for_each(|name| {
            fs::set_permissions(self.folder.join(name), Permissions::from_mode(0o600))
        });

        match secret.map_err(Failure::during("Cannot protect the new files")) {
            Ok(()) => Ok(self),
            Err(failure) => Err(self.delete_after(failure)),
        }
    }

    pub(crate) fn copy_folder(self, from: &Path, to: &str) -> Result<Self, Failure> {
        match file::copy_below(from, &self.folder.join(to)) {
            Ok(()) => Ok(self),
            Err(error) => {
                let failure = Failure::during(format!("Cannot copy {}", from.display()))(error);

                Err(self.delete_after(failure))
            }
        }
    }

    /// Each replaced file keeps its permissions, and comes back when a later one cannot be written.
    pub(crate) fn move_to(self, new: &[String], replaced: &[&str]) -> Result<(), Failure> {
        let kept = replaced
            .iter()
            .try_for_each(|place| self.keep_what_is_at(place));

        if let Err(failure) = kept {
            return Err(self.delete_after(failure));
        }

        self.move_all(
            new.iter()
                .map(String::as_str)
                .chain(replaced.iter().copied()),
        )
    }

    pub(crate) fn move_to_new(self, places: &[String]) -> Result<(), Failure> {
        self.move_all(places.iter().map(String::as_str))
    }

    fn move_all<'place>(self, places: impl Iterator<Item = &'place str>) -> Result<(), Failure> {
        let mut moved = Vec::new();

        for place in places {
            if let Err(failure) = self.move_one(place) {
                return Err(self.undo(&moved, failure));
            }
            moved.push(place);
        }

        self.delete()
    }

    /// The folder stays when it holds the only copy of what was replaced.
    fn undo(self, moved: &[&str], failure: Failure) -> Failure {
        let kept = self.folder.join(KEPT_FILES);

        match self.take_back(moved) {
            Err(error) if kept.exists() => failure.and(Err(Failure::during(format!(
                "Cannot take back the new files. The files as they were are in {}",
                kept.display()
            ))(error))),
            returned => {
                let returned = returned.map_err(Failure::during("Cannot take back the new files"));

                self.delete_after(failure.and(returned))
            }
        }
    }

    fn take_back(&self, moved: &[&str]) -> io::Result<()> {
        moved
            .iter()
            .map(|place| self.take_one_back(place))
            .fold(Ok(()), Result::and)
    }

    fn take_one_back(&self, place: &str) -> io::Result<()> {
        let before = self.kept(place);

        if before.exists() {
            return fs::rename(before, self.root.join(place));
        }

        fs::rename(self.root.join(place), self.folder.join(place))
    }

    fn keep_what_is_at(&self, replaced: &str) -> Result<(), Failure> {
        let original = self.root.join(replaced);
        let kept = self.kept(replaced);

        if matches!(original.try_exists(), Ok(false)) {
            return Ok(());
        }

        kept.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::copy(&original, &kept))
            .and_then(|_| fs::metadata(&original))
            .and_then(|file| fs::set_permissions(self.folder.join(replaced), file.permissions()))
            .map_err(Failure::during(format!("Cannot write {replaced}")))
    }

    fn kept(&self, replaced: &str) -> PathBuf {
        self.folder.join(KEPT_FILES).join(replaced)
    }

    fn move_one(&self, place: &str) -> Result<(), Failure> {
        let target = self.root.join(place);

        target
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::rename(self.folder.join(place), &target))
            .map_err(Failure::during(format!("Cannot write {place}")))
    }

    fn delete_after(self, failure: Failure) -> Failure {
        failure.and(self.delete())
    }

    fn delete(self) -> Result<(), Failure> {
        fs::remove_dir_all(&self.folder).map_err(Failure::during(format!(
            "Cannot delete {}",
            self.folder.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    fn new_files(names: &[&str]) -> BTreeMap<String, String> {
        names
            .iter()
            .map(|name| ((*name).to_owned(), "new".to_owned()))
            .collect()
    }

    fn read_then_delete(root: &Path, name: &str) -> io::Result<String> {
        let text = fs::read_to_string(root.join(name));
        fs::remove_dir_all(root)?;

        text
    }

    #[test]
    fn takes_back_what_is_moved_when_the_next_place_is_refused() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("orbel-prepared-{}", process::id()));
        fs::create_dir_all(&root)?;
        fs::write(root.join("migrations"), "Not a folder.")?;
        fs::write(root.join("note.json"), "mine")?;
        let files = new_files(&[
            "src/Users/User.php",
            "migrations/create_users.sql",
            "note.json",
        ]);
        let places = ["src/Users", "migrations/create_users.sql"].map(str::to_owned);

        let result = PreparedFiles::write(&root, &files)
            .and_then(|files| files.move_to(&places, &["note.json"]));

        let users_remain = root.join("src/Users").exists();
        let names = fs::read_dir(&root)?.count();
        let note = read_then_delete(&root, "note.json")?;
        assert!(result.is_err());
        assert!(!users_remain);
        assert_eq!(names, 3, "only migrations, the note and the empty src stay");
        assert_eq!(note, "mine");
        Ok(())
    }

    #[test]
    fn brings_a_replaced_file_back_when_the_next_one_is_refused() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("orbel-replaced-{}", process::id()));
        fs::create_dir_all(&root)?;
        fs::write(root.join("first.php"), "mine")?;
        fs::write(root.join("folder"), "Not a folder.")?;
        let files = new_files(&["first.php", "folder/second.php"]);

        let result = PreparedFiles::write(&root, &files)
            .and_then(|files| files.move_to(&[], &["first.php", "folder/second.php"]));

        let first = read_then_delete(&root, "first.php")?;
        assert!(result.is_err());
        assert_eq!(first, "mine");
        Ok(())
    }

    #[test]
    fn keeps_the_only_copy_of_a_file_that_cannot_come_back() -> io::Result<()> {
        for (kept, stays) in [(".kept/gone", true), ("gone", false)] {
            let root = std::env::temp_dir().join(format!("orbel-{stays}-{}", process::id()));
            let folder = root.join("prepared");
            fs::create_dir_all(folder.join(kept))?;
            fs::write(folder.join(kept).join("first.php"), "mine")?;
            let files = PreparedFiles {
                root: &root,
                folder: folder.clone(),
            };

            let failure = files.undo(&["gone/first.php"], Failure::refused("Refused."));

            let is_there = folder.join(kept).join("first.php").exists();
            fs::remove_dir_all(&root)?;
            assert_eq!(is_there, stays, "{failure}");
            assert_eq!(failure.to_string().contains("prepared/.kept"), stays);
        }
        Ok(())
    }
}
