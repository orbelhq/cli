use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{fs, process};

use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::file;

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
        fs::create_dir(&folder).map_err(Failure::during(format!(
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

    pub(crate) fn copy_folder(self, from: &Path, to: &str) -> Result<Self, Failure> {
        match file::copy_below(from, &self.folder.join(to)) {
            Ok(()) => Ok(self),
            Err(error) => {
                let failure = Failure::during(format!("Cannot copy {}", from.display()))(error);

                Err(self.delete_after(failure))
            }
        }
    }

    /// The replaced file moves last: taking it back would lose the one of the project.
    pub(crate) fn move_to(self, new: &[String], replaced: &str) -> Result<(), Failure> {
        if let Err(failure) = self.keep_the_permissions_of(replaced) {
            return Err(self.delete_after(failure));
        }

        self.move_all(new.iter().map(String::as_str).chain([replaced]))
    }

    pub(crate) fn move_to_new(self, places: &[String]) -> Result<(), Failure> {
        self.move_all(places.iter().map(String::as_str))
    }

    fn move_all<'place>(self, places: impl Iterator<Item = &'place str>) -> Result<(), Failure> {
        let mut moved = Vec::new();

        for place in places {
            if let Err(failure) = self.move_one(place) {
                let returned = self.take_back(&moved);

                return Err(self.delete_after(failure.and(returned)));
            }
            moved.push(place);
        }

        self.delete()
    }

    fn take_back(&self, moved: &[&str]) -> Result<(), Failure> {
        moved
            .iter()
            .map(|place| fs::rename(self.root.join(place), self.folder.join(place)))
            .fold(Ok(()), Result::and)
            .map_err(Failure::during("Cannot take back the new files"))
    }

    fn keep_the_permissions_of(&self, replaced: &str) -> Result<(), Failure> {
        match fs::metadata(self.root.join(replaced)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            metadata => metadata
                .and_then(|file| {
                    fs::set_permissions(self.folder.join(replaced), file.permissions())
                })
                .map_err(Failure::during(format!("Cannot write {replaced}"))),
        }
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

    #[test]
    fn takes_back_what_is_moved_when_the_next_place_is_refused() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("orbel-prepared-{}", process::id()));
        fs::create_dir_all(&root)?;
        fs::write(root.join("migrations"), "Not a folder.")?;
        fs::write(root.join("note.json"), "mine")?;
        let files = [
            "src/Users/User.php",
            "migrations/create_users.sql",
            "note.json",
        ]
        .map(|name| (name.to_owned(), "new".to_owned()))
        .into();
        let places = ["src/Users", "migrations/create_users.sql"].map(str::to_owned);

        let result = PreparedFiles::write(&root, &files)
            .and_then(|files| files.move_to(&places, "note.json"));

        let users_remain = root.join("src/Users").exists();
        let names = fs::read_dir(&root)?.count();
        let note = fs::read_to_string(root.join("note.json"))?;
        fs::remove_dir_all(&root)?;
        assert!(result.is_err());
        assert!(!users_remain);
        assert_eq!(names, 3, "only migrations, the note and the empty src stay");
        assert_eq!(note, "mine");
        Ok(())
    }
}
