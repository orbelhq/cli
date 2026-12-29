use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use crate::failure::Failure;
use crate::file;

pub(super) struct Folder<'project> {
    root: &'project Path,
}

impl<'project> Folder<'project> {
    pub(super) fn new(root: &'project Path) -> Self {
        Self { root }
    }

    /// A link or `..` could lead out of the project.
    pub(super) fn may_lead_outside(&self, name: &str) -> bool {
        let mut current = PathBuf::from(self.root);

        Path::new(name).components().any(|component| {
            current.push(component);
            !matches!(component, Component::Normal(_)) || current.is_symlink()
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

    pub(super) fn delete(&self, name: &str) -> Result<(), Failure> {
        let path = self.root.join(name);
        let delete_failure = || Failure::during(format!("Cannot delete {name}"));
        fs::remove_file(&path).map_err(delete_failure())?;

        match path.parent().map(fs::remove_dir) {
            Some(Err(error)) if error.kind() != ErrorKind::DirectoryNotEmpty => {
                Err(delete_failure()(error))
            }
            _ => Ok(()),
        }
    }
}
