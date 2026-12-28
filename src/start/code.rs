use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

const WATCHED: [&str; 5] = ["src", "migrations", "composer.lock", ".env", ".env.example"];

#[derive(PartialEq, Eq)]
pub(super) struct Code {
    files: Vec<(PathBuf, SystemTime, u64)>,
}

impl Code {
    pub(super) fn of(root: &Path) -> Self {
        let mut files = Vec::new();

        for name in WATCHED {
            // A file that goes away during the reading counts as a change.
            files.extend(under(&root.join(name)).unwrap_or_default());
        }

        files.sort();

        Self { files }
    }
}

fn under(path: &Path) -> io::Result<Vec<(PathBuf, SystemTime, u64)>> {
    let state = fs::symlink_metadata(path)?;

    if !state.is_dir() {
        return Ok(vec![(path.to_owned(), state.modified()?, state.len())]);
    }

    let mut files = Vec::new();

    for entry in fs::read_dir(path)? {
        files.extend(under(&entry?.path()).unwrap_or_default());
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

        let empty = Code::of(&root);
        fs::write(&file, "one").unwrap();
        let added = Code::of(&root);
        fs::write(&file, "three").unwrap();
        let changed = Code::of(&root);
        fs::remove_file(&file).unwrap();

        assert!(empty != added);
        assert!(added != changed);
        assert!(changed == changed && Code::of(&root) == empty);
        fs::remove_dir_all(&root).unwrap();
    }
}
