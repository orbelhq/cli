use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

use crate::project::copied_code::{PACKAGES, is_left_alone};

const WATCHED_PATHS: [&str; 6] = [
    "src",
    "migrations",
    "composer.lock",
    "compose.yaml",
    ".env",
    ".env.example",
];

#[derive(PartialEq, Eq)]
pub(super) struct Snapshot {
    files: Vec<(PathBuf, SystemTime, u64)>,
}

impl Snapshot {
    pub(super) fn take(root: &Path) -> Self {
        let mut files = Vec::new();

        for name in WATCHED_PATHS {
            // A file that goes away during the reading counts as a change.
            files.extend(files_in(&root.join(name)).unwrap_or_default());
        }
        for path in paths_in_production(&root.join(PACKAGES)).unwrap_or_default() {
            files.extend(files_in(&path).unwrap_or_default());
        }

        files.sort();

        Self { files }
    }
}

fn paths_in_production(packages: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();

    for package in fs::read_dir(packages)? {
        let Ok(entries) = fs::read_dir(package?.path()) else {
            continue;
        };
        let entries = entries.collect::<io::Result<Vec<_>>>()?.into_iter();
        let in_production = entries.filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();

            !name.starts_with('.') && !is_left_alone(&name)
        });

        paths.extend(in_production.map(|entry| entry.path()));
    }

    Ok(paths)
}

fn files_in(path: &Path) -> io::Result<Vec<(PathBuf, SystemTime, u64)>> {
    // A link to a folder could lead back to it, and never end.
    let metadata = match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => metadata,
        _ => fs::symlink_metadata(path)?,
    };

    if !metadata.is_dir() {
        return Ok(vec![(
            path.to_owned(),
            metadata.modified()?,
            metadata.len(),
        )]);
    }

    let mut files = Vec::new();

    for entry in fs::read_dir(path)? {
        files.extend(files_in(&entry?.path()).unwrap_or_default());
    }

    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_a_file_that_is_added_changed_or_removed() {
        let root = std::env::temp_dir().join(format!("orbel-code-{}", std::process::id()));
        fs::create_dir_all(root.join("src/Orders/Domain")).unwrap();
        let file = root.join("src/Orders/Domain/Order.php");

        let empty = Snapshot::take(&root);
        fs::write(&file, "one").unwrap();
        let added = Snapshot::take(&root);
        fs::write(&file, "three").unwrap();
        let changed = Snapshot::take(&root);
        fs::remove_file(&file).unwrap();

        assert!(empty != added);
        assert!(added != changed);
        assert!(changed == changed && Snapshot::take(&root) == empty);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn follows_a_copied_package_without_its_tests() {
        let root = std::env::temp_dir().join(format!("orbel-packages-{}", std::process::id()));
        fs::create_dir_all(root.join("packages/auth/src")).unwrap();
        fs::create_dir_all(root.join("packages/auth/tests")).unwrap();
        fs::write(root.join("packages/README.md"), "").unwrap();

        let before = Snapshot::take(&root);
        fs::write(root.join("packages/auth/tests/OtpTest.php"), "").unwrap();
        fs::write(root.join("packages/auth/.phpunit.cache"), "").unwrap();
        let tested = Snapshot::take(&root);
        fs::write(root.join("packages/auth/src/Otp.php"), "").unwrap();
        let changed = Snapshot::take(&root);

        fs::remove_dir_all(&root).unwrap();
        assert!(before == tested);
        assert!(tested != changed);
    }
}
