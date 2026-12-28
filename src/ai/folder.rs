use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use crate::failure::Failure;
use crate::file;

/// The folder of the project. Nothing is read or written outside of it.
pub(super) struct Folder<'project> {
    root: &'project Path,
}

impl<'project> Folder<'project> {
    pub(super) fn of(root: &'project Path) -> Self {
        Self { root }
    }

    /// A link, or a name with `..`, could lead somewhere else.
    pub(super) fn may_leave(&self, name: &str) -> bool {
        let mut place = PathBuf::from(self.root);

        Path::new(name).components().any(|part| {
            place.push(part);
            !matches!(part, Component::Normal(_)) || place.is_symlink()
        })
    }

    pub(super) fn read(&self, name: &str) -> Result<Option<String>, Failure> {
        match fs::read_to_string(self.root.join(name)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Failure::during(format!("Cannot read {name}"))(error)),
        }
    }

    pub(super) fn write(&self, name: &str, text: &str) -> Result<(), Failure> {
        let path = self.root.join(name);

        path.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| file::replace(&path, text.as_bytes(), 0o644))
            .map_err(Failure::during(format!("Cannot write {name}")))
    }

    /// Deletes a file, and its folder when nothing else is in it.
    pub(super) fn delete(&self, name: &str) -> Result<(), Failure> {
        let path = self.root.join(name);
        let failed = || Failure::during(format!("Cannot delete {name}"));
        fs::remove_file(&path).map_err(failed())?;

        match path.parent().map(fs::remove_dir) {
            Some(Err(error)) if error.kind() != ErrorKind::DirectoryNotEmpty => {
                Err(failed()(error))
            }
            _ => Ok(()),
        }
    }
}
