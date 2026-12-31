use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::failure::Failure;
use crate::folder::file::checksum;
use crate::project::copied_code::{PACKAGES, is_left_alone};
use crate::project::migration_folders::{MIGRATIONS, database_folders};

const VERSIONS: &str = "composer.lock";

/// What a server compares with its own files (G10).
#[derive(PartialEq)]
pub(crate) struct Fingerprint {
    pub(crate) code: String,
    pub(crate) migrations: BTreeMap<String, String>,
}

impl Fingerprint {
    pub(crate) fn of(root: &Path) -> Result<Self, Failure> {
        Ok(Self {
            code: of_code(root)?,
            migrations: of_migrations(root)?,
        })
    }
}

fn of_code(root: &Path) -> Result<String, Failure> {
    let mut files = files_below(root, visible_entries(root, Path::new("src"))?)?;

    for package in visible_entries(root, Path::new(PACKAGES))? {
        files.extend(files_of_package(root, &package)?);
    }

    if root.join(VERSIONS).is_file() {
        files.push(PathBuf::from(VERSIONS));
    }

    files.sort_by(|one, other| one.as_os_str().cmp(other.as_os_str()));
    let mut lines = Vec::new();

    for file in files {
        lines.extend(file.as_os_str().as_bytes());
        lines.push(0);
        lines.extend(of_file(root, &file)?.as_bytes());
        lines.push(b'\n');
    }

    Ok(checksum(&lines))
}

/// By the name of the file, also in the folder of one database.
fn of_migrations(root: &Path) -> Result<BTreeMap<String, String>, Failure> {
    let mut migrations = visible_entries(root, Path::new(MIGRATIONS))?;

    for folder in database_folders() {
        migrations.extend(visible_entries(root, Path::new(&folder))?);
    }

    migrations
        .iter()
        .filter(|path| path.extension().is_some_and(|kind| kind == "sql"))
        .map(|path| Ok((name_of(path), of_file(root, path)?)))
        .collect()
}

pub(crate) fn of_file(root: &Path, file: &Path) -> Result<String, Failure> {
    refuse_link(root, file)?;

    fs::read(root.join(file))
        .map(|content| checksum(&content))
        .map_err(Failure::during(format!("Cannot read {}", file.display())))
}

fn files_of_package(root: &Path, package: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut entries = visible_entries(root, package)?;
    entries.retain(|entry| {
        if root.join(entry).is_dir() {
            !is_left_alone(&name_of(entry))
        } else {
            entry.extension().is_none_or(|kind| kind != "md")
        }
    });

    files_below(root, entries)
}

fn files_below(root: &Path, entries: Vec<PathBuf>) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();
    let mut pending = entries;

    while let Some(path) = pending.pop() {
        if root.join(&path).is_dir() {
            pending.extend(visible_entries(root, &path)?);
        } else {
            files.push(path);
        }
    }

    Ok(files)
}

/// Nothing for a folder that does not exist.
fn visible_entries(root: &Path, folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    refuse_link(root, folder)?;
    let path = root.join(folder);

    if !path.is_dir() {
        return Ok(Vec::new());
    }

    let names = fs::read_dir(&path)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.file_name()))
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(Failure::during(format!("Cannot read {}", folder.display())))?;

    Ok(names
        .iter()
        .filter(|name| !name.as_bytes().starts_with(b"."))
        .map(|name| folder.join(name))
        .collect())
}

fn refuse_link(root: &Path, path: &Path) -> Result<(), Failure> {
    if !root.join(path).is_symlink() {
        return Ok(());
    }

    Err(Failure::refused(format!(
        "{} is a link, so nobody can approve what it leads to. Put a copy of the files there.",
        path.display()
    )))
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn gives_what_the_core_expects() -> Result<(), Failure> {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cli/approve/fingerprint");
        let project = example.join("project");
        let expected = fs::read_to_string(example.join("expected.json"))
            .map_err(Failure::during("expected.json"))?;
        let expected: Value =
            serde_json::from_str(&expected).map_err(Failure::during("expected.json"))?;

        let found = Fingerprint::of(&project)?;

        assert_eq!(
            json!({"code": found.code, "migrations": found.migrations}),
            expected
        );
        Ok(())
    }
}
