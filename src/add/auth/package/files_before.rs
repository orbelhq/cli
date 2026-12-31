use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::failure::Failure;
use crate::folder::Folder;

const LOCK: &str = "composer.lock";

/// What the project gets back when a change fails after its first file.
pub(super) struct FilesBefore<'project> {
    root: &'project Path,
    texts: BTreeMap<&'static str, Option<String>>,
    written: BTreeMap<&'static str, &'project str>,
}

impl<'project> FilesBefore<'project> {
    pub(super) fn read(
        root: &'project Path,
        written: BTreeMap<&'static str, &'project str>,
    ) -> Result<Self, Failure> {
        let folder = Folder::new(root);
        let names = written.keys().copied().chain([LOCK]);
        let texts = names
            .map(|name| folder.read(name).map(|text| (name, text)))
            .collect::<Result<_, _>>()?;

        Ok(Self {
            root,
            texts,
            written,
        })
    }

    /// Each file is tried, also after a failure, so the project loses as little as possible.
    pub(super) fn put_back(&self, new_folder: &str) -> Result<(), Failure> {
        self.texts
            .iter()
            .map(|(name, text)| self.put_one_back(name, text.as_deref(), new_folder))
            .chain([self.delete_folder(new_folder)])
            .filter_map(Result::err)
            .reduce(|first, second| first.and(Err(second)))
            .map_or(Ok(()), Err)
    }

    fn put_one_back(
        &self,
        name: &str,
        before: Option<&str>,
        new_folder: &str,
    ) -> Result<(), Failure> {
        let folder = Folder::new(self.root);
        let now = folder.read(name)?;

        if now.as_deref() == before {
            return Ok(());
        }
        if name != LOCK && now.as_deref() != self.written.get(name).copied() {
            return Err(Failure::refused(format!(
                "{name} changed while Composer was working, so it stays as it is. Take \
                 {new_folder} out of it."
            )));
        }

        before.map_or_else(
            || delete_file(&self.root.join(name)),
            |text| folder.write(name, text),
        )
    }

    fn delete_folder(&self, name: &str) -> Result<(), Failure> {
        let folder = self.root.join(name);
        let deleted = fs::remove_dir_all(&folder)
            .and_then(|()| folder.parent().map_or(Ok(()), fs::remove_dir));

        match deleted {
            Err(error) if error.kind() != ErrorKind::DirectoryNotEmpty => {
                Err(Failure::during(format!("Cannot delete {name}"))(error))
            }
            _ => Ok(()),
        }
    }
}

fn delete_file(path: &Path) -> Result<(), Failure> {
    fs::remove_file(path).map_err(Failure::during(format!("Cannot delete {}", path.display())))
}
